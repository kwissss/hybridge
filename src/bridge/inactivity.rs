use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::answer_style::duration;
use super::cards::{GREEN, YELLOW, notification, unix};
use super::commands::Level;
use super::commands::inactivity::{INACTIVITY, answer};
use super::directory::{Player, Unknown, Waiting};
use super::discord_text::OutsideText;
use super::lookup_answers::AskedPlayer;
use super::{Action, Card, Core, Link, Part, Requester, durations};

const ENDED: &str = "Your inactivity notice ended. If you're still away, set a new one with the \
                     inactivity command.";
const LINK_FIRST: &str = "Link your Minecraft account first, with /link on Discord.";

// The reason shows as one line of small text on the member card.
pub(super) const LONGEST_REASON: u16 = 100;

// A linked member's note to the officers that they are away until a time.
#[derive(Debug, Clone, PartialEq)]
pub struct InactivityNotice {
    pub member: NonZeroU64,
    // Empty when the member gave no reason.
    pub reason: String,
    pub until: SystemTime,
}

// The time after the end of a notice in which the purge still spares the member.
const GRACE: Duration = Duration::from_secs(3 * 86_400);

#[derive(Debug, Clone, PartialEq)]
pub struct InactivityGrace {
    pub member: NonZeroU64,
    pub until: SystemTime,
}

#[derive(Default)]
pub struct InactivityNotices {
    list: Vec<InactivityNotice>,
    graces: Vec<InactivityGrace>,
    pub(super) finding: Waiting<OfficerNotice>,
}

// The notice that an officer sets for the player whom they name.
pub(super) struct OfficerNotice {
    pub(super) officer: NonZeroU64,
    pub(super) officer_name: String,
    pub(super) requester: Requester,
    pub(super) length: String,
    pub(super) reason: String,
}

impl InactivityNotices {
    pub fn new(list: Vec<InactivityNotice>, graces: Vec<InactivityGrace>) -> Self {
        Self {
            list,
            graces,
            finding: Waiting::default(),
        }
    }

    fn of(&self, member: NonZeroU64) -> Option<&InactivityNotice> {
        self.list.iter().find(|notice| notice.member == member)
    }

    pub(super) fn in_grace(&self, member: NonZeroU64) -> bool {
        self.graces.iter().any(|grace| grace.member == member)
    }

    fn start_grace(&mut self, member: NonZeroU64, ended: SystemTime) {
        self.end_grace(member);
        self.graces.push(InactivityGrace {
            member,
            until: ended + GRACE,
        });
    }

    fn end_grace(&mut self, member: NonZeroU64) -> bool {
        let before = self.graces.len();
        self.graces.retain(|grace| grace.member != member);
        self.graces.len() < before
    }

    // A member has one notice, so a new one replaces theirs.
    fn set(&mut self, notice: InactivityNotice) {
        self.remove(notice.member);
        self.list.push(notice);
    }

    fn remove(&mut self, member: NonZeroU64) {
        self.list.retain(|notice| notice.member != member);
    }

    fn expire(&mut self, wall: SystemTime) -> Vec<InactivityNotice> {
        let ended = self.list.extract_if(.., |notice| notice.until <= wall);
        ended.collect()
    }

    fn save(&self) -> Action {
        Action::Save(Part::InactivityNotices(self.list.clone()))
    }

    fn save_graces(&self) -> Action {
        Action::Save(Part::InactivityGraces(self.graces.clone()))
    }
}

// A changed notice: the answer in the game, the answer on Discord, and what follows.
pub(super) struct NoticeChange {
    pub(super) line: String,
    pub(super) text: String,
    pub(super) actions: Vec<Action>,
}

impl Core {
    pub(super) fn inactivity_notice(&self, member: NonZeroU64) -> Option<&InactivityNotice> {
        self.inactivity_notices.of(member)
    }

    pub(super) fn find_notice_player(
        &mut self,
        player: &str,
        notice: OfficerNotice,
        now: Instant,
    ) -> Vec<Action> {
        let (wait, requester) = notice.requester.waits(true);
        let notice = OfficerNotice {
            requester,
            ..notice
        };
        self.inactivity_notices.finding.push(player, notice);
        let mut actions: Vec<Action> = wait.into_iter().collect();
        actions.extend(self.find_uuid(player, now));
        actions
    }

    pub(super) fn notice_player_found(
        &mut self,
        notice: OfficerNotice,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        let link = match found {
            Err(unknown) => Err(unknown.text().plain().to_string()),
            Ok(player) => self.link_of_uuid(player.uuid).cloned().ok_or(format!(
                "{} has no linked Discord account. Link it with /forcelink first.",
                player.name.plain()
            )),
        };
        let changed = link.and_then(|link| {
            let others = link.discord != notice.officer;
            let officer = others.then_some(notice.officer_name.as_str());
            self.set_inactivity(Some(link), officer, &notice.length, &notice.reason, now)
        });
        answer(self, notice.requester, INACTIVITY.title, changed)
    }

    // The officer is the one who sets it for another member, or None for the own notice.
    pub(super) fn set_inactivity(
        &mut self,
        link: Option<Link>,
        officer: Option<&str>,
        length: &str,
        reason: &str,
        now: Instant,
    ) -> Result<NoticeChange, String> {
        let link = link.ok_or(LINK_FIRST)?;
        let length = durations::parse(length).ok_or(durations::UNREADABLE)?;
        let reason = reason.split_whitespace().collect::<Vec<_>>().join(" ");
        if reason.chars().count() > usize::from(LONGEST_REASON) {
            return Err(format!(
                "The reason is too long. Shorten it to {LONGEST_REASON} characters or fewer."
            ));
        }
        // The purge skips members who are away, so a notice needs an end that admins accept.
        let longest = self.settings.max_inactivity();
        if length > longest {
            return Err(format!(
                "The longest inactivity notice is {}. Pick a shorter one.",
                duration(longest)
            ));
        }
        let until = self.wall_time(now) + length;
        self.inactivity_notices.set(InactivityNotice {
            member: link.discord,
            reason: reason.clone(),
            until,
        });
        let ends = format!("<t:{}:f>", unix(until));
        let mut fields = vec![("Until".to_string(), ends.clone())];
        if !reason.is_empty() {
            fields.push(("Reason".into(), OutsideText::from(reason).to_string()));
        }
        let name = self.link_name(&link);
        let away = match officer {
            Some(officer) => format!("{officer} set an inactivity notice for {}", name.plain()),
            None => format!("{} is away", name.plain()),
        };
        let post = notification(&away, Some(link.uuid), YELLOW).with_facts(fields);
        let mut actions = self.inactivity_changed(post);
        // The new notice brings its own grace, and none when an officer removes it.
        if self.inactivity_notices.end_grace(link.discord) {
            actions.push(self.inactivity_notices.save_graces());
        }
        let length = duration(length);
        let (line, text) = match officer {
            Some(_) => (
                format!("Set the inactivity notice of {} for {length}", name.plain()),
                format!("Set the inactivity notice of {name} for {length}"),
            ),
            None => {
                let set = format!("Inactivity notice set for {length}");
                (set.clone(), set)
            }
        };
        Ok(NoticeChange {
            line: format!("{line}."),
            text: format!("{text}, until {ends}."),
            actions,
        })
    }

    // Without a player, the member ends their own notice. Officers can remove any notice.
    pub(super) fn end_inactivity(
        &mut self,
        link: Option<Link>,
        player: Option<AskedPlayer>,
        level: Level,
        officer: &str,
        now: Instant,
    ) -> Result<NoticeChange, String> {
        let player = player.map(|player| match player {
            AskedPlayer::Named(name) => (self.link_of_player(&name).cloned(), name),
            AskedPlayer::Known(Player { uuid, name }) => {
                (self.link_of_uuid(uuid).cloned(), name.plain().into())
            }
        });
        let mut actions = Vec::new();
        let others = player.filter(|(target, _)| target.is_none() || *target != link);
        let (target, text, post) = match others {
            Some((target, player)) => {
                if level < Level::Officer {
                    return Err("Only officers can end another player's notice.".into());
                }
                let target = target
                    .filter(|target| self.inactivity_notice(target.discord).is_some())
                    .ok_or(format!(
                        "{player} has no inactivity notice. Check the name, or see who is away \
                         on the Members page."
                    ))?;
                let name = self.link_name(&target).plain().to_string();
                let text = format!("Removed the inactivity notice of {name}.");
                let post = format!("{officer} removed the inactivity notice of {name}");
                let post = notification(&post, Some(target.uuid), YELLOW);
                (target, text, post)
            }
            None => {
                let link = link.ok_or(LINK_FIRST)?;
                if self.inactivity_notice(link.discord).is_none() {
                    return Err(
                        "You have no inactivity notice. Set one with the inactivity \
                                command before you go away."
                            .into(),
                    );
                }
                let wall = self.wall_time(now);
                self.inactivity_notices.start_grace(link.discord, wall);
                actions.push(self.inactivity_notices.save_graces());
                let name = self.link_name(&link);
                let post =
                    notification(&format!("{} is back", name.plain()), Some(link.uuid), GREEN);
                (link, "Your inactivity notice ended.".into(), post)
            }
        };
        self.inactivity_notices.remove(target.discord);
        actions.extend(self.inactivity_changed(post));
        Ok(NoticeChange {
            line: text.clone(),
            text: OutsideText::from(&text).to_string(),
            actions,
        })
    }

    fn inactivity_changed(&mut self, post: Card) -> Vec<Action> {
        let mut actions = vec![self.inactivity_notices.save()];
        if let Some(channel) = self.settings.officer_channel() {
            actions.extend(self.post_card(channel, post));
        }
        actions
    }

    pub(super) fn expire_inactivity_notices(&mut self, now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let notices = &mut self.inactivity_notices;
        let ended = notices.expire(wall);
        let graces = notices.graces.clone();
        for notice in &ended {
            notices.start_grace(notice.member, notice.until);
        }
        notices.graces.retain(|grace| grace.until > wall);
        let mut actions = Vec::new();
        // Before the notices, so a stop between the two saves can't cost a member the grace.
        if notices.graces != graces {
            actions.push(notices.save_graces());
        }
        if !ended.is_empty() {
            actions.push(notices.save());
        }
        actions.extend(ended.iter().map(|notice| Action::DirectMessage {
            member: notice.member,
            card: Card::titled(INACTIVITY.title, ENDED, YELLOW),
        }));
        actions
    }
}
