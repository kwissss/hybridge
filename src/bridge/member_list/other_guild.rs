// The bridge account can be in another guild than the one whose members have the roles and records.
// The list of that guild would take them all, so it counts only once an admin confirms the guild.
use std::collections::HashMap;
use std::time::Instant;

use super::{ListAnnouncement, MemberList, REFRESH};
use crate::bridge::directory::{Announcement, Waiting};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::guild_question::guild_alert;
use crate::bridge::guild_ranks::Rank;
use crate::bridge::guild_reads::Answer;
use crate::bridge::{Action, Core, Part, PlayerUuid};

// The guild of the last member list that counted, with the changes since.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KeptGuild {
    pub name: String,
    // By UUID, without the pending names.
    pub members: Vec<(PlayerUuid, Option<Rank>)>,
    pub question: Option<NewGuild>,
}

// The other guild that the bridge asked the admins about.
#[derive(Debug, Clone, PartialEq)]
pub struct NewGuild {
    pub name: String,
    // An admin confirmed it, and no list of it came since.
    pub confirmed: bool,
}

#[derive(Default)]
pub(super) struct GuildCheck {
    // None until the first list that counts, also in a database from before the bridge kept it.
    kept: Option<KeptGuild>,
    saved: Option<KeptGuild>,
    // The account can be in another guild than the kept one, and no list showed since that it
    // isn't.
    unchecked: bool,
    // A read of the list failed since then.
    unread: bool,
    // The other guild that a cut list named since then. A guild with a new name looks the same.
    cut: Option<String>,
    // Counts up when the guild can be another one, or is, so no news from before it counts.
    checks: u32,
    // The list that waits for the lookups of its names.
    held: Option<HeldList>,
}

// What a guild notification changes beside its post.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::bridge) enum News {
    Counts,
    // It counts once a list shows that this check found the kept guild.
    Waits(u32),
    Never,
}

struct HeldList {
    answer: Answer,
    finding: Waiting<()>,
}

const MUST_CONFIRM: &str = "The bridge account is in another guild now. An admin must confirm it on the first page of /config.";
const CHECKING: &str =
    "Hybridge is checking which guild the bridge account is in. Try again in a minute.";
const NOT_READ: &str = "Hybridge couldn't read which guild the bridge account is in. It keeps trying, and an admin can confirm the guild on the first page of /config.";
const NOT_WHOLE: &str =
    "Hybridge couldn't read the whole member list of the guild yet. Try again in a minute.";

impl KeptGuild {
    fn confirmed(&self, name: &str) -> bool {
        (self.question.as_ref()).is_some_and(|guild| guild.confirmed && guild.name == name)
    }
}

impl GuildCheck {
    pub(super) fn new(kept: Option<KeptGuild>) -> Self {
        Self {
            saved: kept.clone(),
            kept,
            ..Self::default()
        }
    }

    // A list with another name is of another guild, unless an admin confirmed that name or at least
    // half of the kept members beside the bridge account are in it, as after a rename.
    pub(super) fn is_other(
        &self,
        name: &str,
        account: Option<PlayerUuid>,
        members: &HashMap<PlayerUuid, Option<Rank>>,
    ) -> bool {
        let Some(kept) = &self.kept else {
            return false;
        };
        if kept.name == name || kept.confirmed(name) {
            return false;
        }
        let others: Vec<PlayerUuid> = (kept.members.iter())
            .map(|(uuid, _)| *uuid)
            .filter(|uuid| account != Some(*uuid))
            .collect();
        let stayed = (others.iter()).filter(|uuid| members.contains_key(uuid));
        2 * stayed.count() < others.len()
    }

    // The account can have joined yet another guild after a list from before its leave.
    pub(super) fn counted(&mut self, name: Option<String>, before_leave: bool) {
        if let Some(name) = name {
            self.kept.get_or_insert_default().name = name;
        }
        if !before_leave {
            self.closed();
        }
    }

    pub(super) fn keeps_guild(&self) -> bool {
        self.kept.is_some()
    }

    fn checked(&mut self) {
        self.unchecked = false;
        self.not_failed();
    }

    fn not_failed(&mut self) {
        self.unread = false;
        self.cut = None;
    }

    fn closed(&mut self) {
        self.checked();
        self.held = None;
        if let Some(kept) = &mut self.kept {
            kept.question = None;
        }
    }
}

impl MemberList {
    pub(in crate::bridge) fn kept_guild(&self) -> Option<&str> {
        self.guild.kept.as_ref().map(|kept| kept.name.as_str())
    }
}

impl Core {
    // Whether the bridge account is in a guild whose list doesn't count, or can be in one. The
    // kept members then keep their roles and records.
    pub(in crate::bridge) fn guild_unconfirmed(&self) -> bool {
        let check = &self.member_list.guild;
        (check.kept.as_ref()).is_some_and(|kept| check.unchecked || kept.question.is_some())
    }

    // Whether the members of the guild with this name do not count now. Before the first list
    // after a start, only the name can tell.
    pub(in crate::bridge) fn guild_not_counted(&self, name: &str) -> bool {
        let kept = self.member_list.guild.kept.as_ref();
        (self.guild_unconfirmed() || !self.member_list.known)
            && kept.is_some_and(|kept| kept.name != name)
    }

    pub(in crate::bridge) fn kept_guild_name(&self) -> Option<&str> {
        self.member_list.kept_guild()
    }

    // The guild of the last list that counted, whose members the bridge shows.
    pub(in crate::bridge) fn listed_guild(&self) -> Option<OutsideText> {
        self.kept_guild_name().map(OutsideText::from)
    }

    // The kept guild and the one that the bridge asks about, until an admin confirms it.
    pub(in crate::bridge) fn guild_asked_about(&self) -> Option<(&str, &str)> {
        let kept = self.member_list.guild.kept.as_ref()?;
        if let Some(named) = &self.member_list.guild.cut {
            return Some((&kept.name, named));
        }
        let asked = kept.question.as_ref().filter(|asked| !asked.confirmed)?;
        Some((&kept.name, &asked.name))
    }

    // The guild that the account should be in, while Hypixel doesn't show which one it is in.
    pub(in crate::bridge) fn guild_unread(&self) -> Option<&str> {
        let check = &self.member_list.guild;
        let unread = check.unread && check.cut.is_none();
        let kept = check.kept.as_ref().filter(|_| unread)?;
        match &kept.question {
            Some(asked) if !asked.confirmed => None,
            Some(confirmed) => Some(&confirmed.name),
            None => Some(&kept.name),
        }
    }

    // None also in the moment between a login or a join and the member list, because the lines
    // that change the guild then wait for the list. See `guild_line_waits`.
    pub(in crate::bridge) fn guild_refusal(&self) -> Option<&'static str> {
        if self.guild_asked_about().is_some() {
            Some(MUST_CONFIRM)
        } else if self.member_list.guild.held.is_some() {
            Some(CHECKING)
        } else {
            self.guild_unread().map(|_| NOT_READ)
        }
    }

    // An admin confirmed the guild, and Hypixel showed only cut lists of it since.
    pub(in crate::bridge) fn guild_list_cut(&self) -> bool {
        self.guild_unconfirmed()
            && !self.member_list.guild.unchecked
            && self.guild_refusal().is_none()
    }

    // Why nothing can go by the members now, who are still those of the kept guild.
    pub(in crate::bridge) fn members_refusal(&self) -> Option<&'static str> {
        if self.guild_list_cut() {
            return Some(NOT_WHOLE);
        }
        let unconfirmed = self.guild_unconfirmed();
        unconfirmed.then(|| self.guild_refusal().unwrap_or(CHECKING))
    }

    // Whether a line that changes the guild waits until the member list shows which one it is.
    pub(in crate::bridge) fn guild_line_waits(&self) -> bool {
        let check = &self.member_list.guild;
        check.kept.is_some() && check.unchecked && self.guild_refusal().is_none()
    }

    // A login or a join. A list from before it says nothing now.
    pub(in crate::bridge) fn guild_unchecked(&mut self) {
        let check = &mut self.member_list.guild;
        check.unchecked = true;
        check.not_failed();
        check.held = None;
        check.checks += 1;
    }

    pub(in crate::bridge) fn guild_news(&self) -> News {
        let check = &self.member_list.guild;
        let asked = check.kept.as_ref().and_then(|kept| kept.question.as_ref());
        match (self.guild_unconfirmed(), asked) {
            (false, _) => News::Counts,
            (true, None) => News::Waits(check.checks),
            (true, Some(_)) => News::Never,
        }
    }

    // News that waited through another check never counts, because it can be of another guild.
    pub(in crate::bridge) fn guild_news_now(&self, news: News) -> News {
        match news {
            News::Waits(check) if check == self.member_list.guild.checks => self.guild_news(),
            News::Waits(_) => News::Never,
            news => news,
        }
    }

    // A cut list still names its guild. The members of a confirmed one count only with a whole
    // list, but nothing holds back the lines that change it.
    pub(super) fn guild_named(&mut self, name: &str, now: Instant) -> Vec<Action> {
        let check = &mut self.member_list.guild;
        let Some(kept) = &check.kept else {
            return vec![];
        };
        if kept.name == name {
            check.closed();
        } else if kept.confirmed(name) {
            check.checked();
        } else {
            check.unchecked = true;
            check.cut = Some(name.into());
        }
        let mut actions = self.late_news_counted(now);
        actions.extend(self.save_kept_guild());
        actions
    }

    pub(super) fn guild_not_read(&mut self) {
        let check = &mut self.member_list.guild;
        check.unread = check.unchecked;
    }

    // The kept members stay for the next guild that the account joins.
    pub(in crate::bridge) fn guild_left(&mut self) -> Option<Action> {
        let check = &mut self.member_list.guild;
        check.closed();
        check.checks += 1;
        self.save_kept_guild()
    }

    // The list ends its read like one that Hypixel did not show, so whatever waits for it goes on.
    // It shows that the account is in a guild, so chat works.
    pub(super) fn list_held(
        &mut self,
        answer: Answer,
        guild: &str,
        pending: Vec<String>,
        now: Instant,
    ) -> Vec<Action> {
        let check = &mut self.member_list.guild;
        check.unchecked = true;
        check.not_failed();
        let mut actions = self.list_not_counted(now);
        actions.extend(self.account_listed(true, now));
        if pending.is_empty() {
            actions.extend(self.ask_about_guild(guild));
            return actions;
        }
        // Each name can be a kept member's. All names wait before the first lookup, because a
        // known answer comes at once.
        let mut finding = Waiting::default();
        for name in &pending {
            finding.push(name, ());
        }
        self.member_list.guild.held = Some(HeldList { answer, finding });
        for name in pending {
            actions.extend(self.find_uuid_in_background(&name, now));
        }
        actions
    }

    pub(super) fn list_not_counted(&mut self, now: Instant) -> Vec<Action> {
        let list = &mut self.member_list;
        list.reading = false;
        list.cut_logged = false;
        list.new_members.read_failed(now + REFRESH);
        self.list_announced(ListAnnouncement::Failed, now)
    }

    pub(super) fn held_list_found(
        &mut self,
        announcement: &Announcement,
        now: Instant,
    ) -> Vec<Action> {
        let ended = |held: &mut HeldList| {
            !held.finding.collect(announcement).is_empty() && held.finding.is_empty()
        };
        let Some(held) = self.member_list.guild.held.take_if(ended) else {
            return vec![];
        };
        let mut actions = self.member_list_looked_up(held.answer, now);
        // The list is from before them.
        actions.extend(self.late_news_counted(now));
        actions
    }

    pub(super) fn ask_about_guild(&mut self, guild: &str) -> Vec<Action> {
        let Some(kept) = &mut self.member_list.guild.kept else {
            return vec![];
        };
        if (kept.question.as_ref()).is_some_and(|asked| asked.name == guild) {
            return vec![];
        }
        kept.question = Some(NewGuild {
            name: guild.into(),
            confirmed: false,
        });
        let alert = guild_alert(kept, guild);
        self.member_list.guild.checks += 1;
        let saved = self.save_kept_guild();
        saved.into_iter().chain([alert]).collect()
    }

    // Marks the guild as confirmed. False when the bridge doesn't ask about it.
    pub(in crate::bridge) fn confirm_guild(&mut self, guild: &str) -> bool {
        if self.guild_unread() == Some(guild) {
            self.member_list.guild.checked();
            return true;
        }
        let check = &mut self.member_list.guild;
        let Some(kept) = &mut check.kept else {
            return false;
        };
        let named = (check.cut.as_deref()).or(kept.question.as_ref().map(|asked| &*asked.name));
        if named != Some(guild) {
            return false;
        }
        kept.question = Some(NewGuild {
            name: guild.into(),
            confirmed: true,
        });
        check.not_failed();
        true
    }

    // Whether the kept guild does not have the player. While a new list is announced, the kept
    // members are still those from before it.
    pub(in crate::bridge) fn kept_guild_lacks(&self, uuid: PlayerUuid) -> bool {
        let kept = self.member_list.guild.kept.as_ref();
        kept.is_some_and(|kept| !kept.members.iter().any(|(member, _)| *member == uuid))
    }

    pub(in crate::bridge) fn save_kept_guild(&mut self) -> Option<Action> {
        let list = &mut self.member_list;
        let kept = list.guild.kept.as_mut()?;
        // After a restart, the members are not known until a list counts.
        if list.known {
            kept.members = (list.members.iter())
                .map(|(uuid, rank)| (*uuid, rank.clone()))
                .collect();
            kept.members.sort_by_key(|(uuid, _)| *uuid);
        }
        if list.guild.saved == list.guild.kept {
            return None;
        }
        list.guild.saved = list.guild.kept.clone();
        Some(Action::Save(Part::KeptGuild(list.guild.kept.clone())))
    }
}
