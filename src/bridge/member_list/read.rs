// The read of the member list, which comes as Hypixel's online list format, rank by rank.
use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::{ListAnnouncement, ListWanted, MemberList};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::guild_ranks::Rank;
use crate::bridge::guild_reads::{Answer, GuildRead};
use crate::bridge::new_members::Joined;
use crate::bridge::rejections::{self, Rejection};
use crate::bridge::{Action, Core, PlayerUuid};

const RETRY: Duration = Duration::from_secs(60);

pub(super) struct MemberListRead {
    // How often the bridge account had left a guild when the read was asked for.
    pub(super) leaves: u32,
}

impl GuildRead for MemberListRead {
    fn kind(&self) -> &'static str {
        "g members"
    }

    fn answered(
        self: Box<Self>,
        core: &mut Core,
        answer: Option<Answer>,
        now: Instant,
    ) -> Vec<Action> {
        let before_leave = self.leaves != core.bridge_account.leaves();
        match answer {
            Some(answer) => core.member_list_read(answer, before_leave, now),
            None => core.member_list_failed(before_leave, now),
        }
    }
}

impl MemberList {
    // Whether at least half of the members beside the bridge account are in the new list too. A
    // member whom it shows by a name that the player directory does not know yet counts as gone.
    // With no other member before, everybody stayed: the Guild Master can leave only after a
    // transfer.
    fn others_stayed(
        &self,
        account: Option<PlayerUuid>,
        members: &HashMap<PlayerUuid, Option<Rank>>,
        pending: &HashMap<String, (String, Option<Rank>)>,
    ) -> bool {
        let named = (self.members.keys())
            .filter(|uuid| account != Some(**uuid))
            .map(|uuid| members.contains_key(uuid));
        let unnamed = self.pending.keys().map(|name| pending.contains_key(name));
        let stayed: Vec<bool> = named.chain(unnamed).collect();
        2 * stayed.iter().filter(|stayed| **stayed).count() >= stayed.len()
    }
}

impl Core {
    // For a feature that needs the online dots more often than the refresh reads them.
    pub(in crate::bridge) fn keep_member_list_newer(&mut self, than: Duration, now: Instant) {
        let old = (self.member_list.read_at).is_none_or(|at| now - at >= than);
        let can_read = self.connections.minecraft() && self.bridge_account.may_read_member_list();
        if old && can_read {
            self.want_member_list(ListWanted::Fresh, now);
        }
    }

    pub(super) fn read_member_list(&mut self) {
        self.member_list.read_sent();
        let leaves = self.bridge_account.leaves();
        self.read_in_game(MemberListRead { leaves });
    }

    // After a login or the bridge account's join, the list goes ahead of the lines that wait.
    // A read that went out before shows the account as it stood then, so this one goes too.
    pub(in crate::bridge) fn member_list_joined(&mut self) {
        self.member_list.read_sent();
        let leaves = self.bridge_account.leaves();
        self.read_first(MemberListRead { leaves });
    }

    // A refusal or a cut list would look like a guild without members, so the old list stays.
    fn member_list_failed(&mut self, before_leave: bool, now: Instant) -> Vec<Action> {
        // The next login reads the list again. Until then, the read stays open, so the lines that
        // change the guild and a run of automatic ranks wait for that list.
        if !self.connections.minecraft() {
            return self.list_announced(ListAnnouncement::Failed, now);
        }
        if !before_leave {
            self.guild_not_read();
        }
        self.member_list.reading = false;
        self.member_list.next_refresh = Some(now + RETRY);
        self.member_list.new_members.read_failed(now + RETRY);
        self.list_announced(ListAnnouncement::Failed, now)
    }

    fn member_list_read(
        &mut self,
        answer: Answer,
        before_leave: bool,
        now: Instant,
    ) -> Vec<Action> {
        let shown = answer.list();
        // Without its name, a whole list can be of another guild than the kept one.
        let named = shown.name.is_some() || !self.member_list.guild.keeps_guild();
        if named && shown.adds_up(answer.online()) {
            return self.member_list_came(answer, before_leave, false, now);
        }
        let mut actions = Vec::new();
        if shown.total.is_none() {
            if let [reply] = answer.lines().as_slice()
                && rejections::rejection(reply) == Some(Rejection::OutsideGuild)
            {
                actions = self.account_listed(false, &OutsideText::from(*reply), now);
            }
        } else if !self.member_list.cut_logged {
            self.member_list.cut_logged = true;
            let lines = answer.lines().into_iter().map(String::from).collect();
            actions.push(Action::LogCutList(lines));
        }
        if let Some(name) = shown.name.filter(|_| !before_leave) {
            actions.extend(self.guild_named(&name, now));
        }
        actions.extend(self.member_list_failed(before_leave, now));
        actions
    }

    pub(super) fn member_list_looked_up(&mut self, answer: Answer, now: Instant) -> Vec<Action> {
        self.member_list_came(answer, false, true, now)
    }

    fn member_list_came(
        &mut self,
        answer: Answer,
        before_leave: bool,
        looked_up: bool,
        now: Instant,
    ) -> Vec<Action> {
        let shown = answer.list();
        self.shown_guild.listed(&shown);
        let mut members = HashMap::new();
        let mut pending = HashMap::new();
        let unranked = (None, &shown.unranked);
        let ranked = (shown.groups.iter()).map(|(rank, names)| (Some(rank), names));
        for (rank, names) in [unranked].into_iter().chain(ranked) {
            for named in names {
                let name = named.rsplit(' ').next().unwrap_or(named).to_string();
                match self.uuid_of(&name) {
                    Some(uuid) => {
                        members.insert(uuid, rank.cloned());
                    }
                    None => {
                        pending.insert(name.to_ascii_lowercase(), (name, rank.cloned()));
                    }
                }
            }
        }
        let mut names: Vec<String> = pending.values().map(|(name, _)| name.clone()).collect();
        names.sort_by_key(|name| name.to_ascii_lowercase());
        let account = self.bridge_account.uuid();
        if let Some(guild) = &shown.name
            && self.member_list.guild.is_other(guild, account, &members)
        {
            return match (before_leave, looked_up) {
                (true, _) => self.list_not_counted(now),
                (false, true) => self.ask_about_guild(guild),
                (false, false) => self.list_held(answer, guild, names, now),
            };
        }
        self.member_list.guild.counted(shown.name, before_leave);
        let mut actions = match looked_up {
            true => vec![],
            false => self.late_news_counted(now),
        };
        let ranks = shown.groups.iter().map(|(rank, _)| rank.clone()).collect();
        let rank_of = |members: &HashMap<PlayerUuid, Option<Rank>>| {
            account.and_then(|uuid| members.get(&uuid).cloned().flatten())
        };
        let account_rank_changed =
            self.member_list.known && rank_of(&self.member_list.members) != rank_of(&members);
        let others_stayed = self.member_list.others_stayed(account, &members, &pending);
        let list = &mut self.member_list;
        // The bridge did not see these members join. After a start, every listed member.
        let unseen: Vec<PlayerUuid> = (members.keys())
            .filter(|uuid| !list.members.contains_key(uuid))
            .copied()
            .collect();
        list.members = members;
        list.left.clear();
        list.ranks.listed(ranks);
        list.known = true;
        list.cut_logged = false;
        list.reading = false;
        list.read_at = Some(now);
        list.pending = pending;
        let (members, pending) = (&list.members, &list.pending);
        list.new_members.listed(|joined| match joined {
            Joined::Player(uuid) => members.get(uuid).is_some_and(Option::is_some),
            Joined::Pending(name) => pending.get(name).is_some_and(|(_, rank)| rank.is_some()),
        });
        list.failed.clear();
        actions.extend(self.forget_other_guilds_ranks());
        // Before the announcement, because its readers can ask for the guild.
        actions.extend(self.joins_missed(&unseen, now));
        // All names wait before the first lookup, because a name that is not valid has its answer
        // at once, which would end the wait before the other names join it.
        for name in &names {
            self.member_list.finding.push(name, ());
        }
        for name in names {
            actions.extend(self.find_uuid_in_background(&name, now));
        }
        let listed = ListAnnouncement::Listed {
            online: answer.online().to_vec(),
            account_rank_changed,
            others_stayed,
            before_leave,
        };
        actions.extend(self.list_announced(listed, now));
        // The account can be in no guild now. The next list checks every member.
        if before_leave {
            self.bans.kick_missed = true;
            return actions;
        }
        // After the list's guild name, which the join alert shows.
        actions.extend(self.account_listed(true, &OutsideText::default(), now));
        // After the reads that the account's standing sends, which a kick would delay.
        let checked = match std::mem::take(&mut self.bans.kick_missed) {
            true => self.member_list.members.keys().copied().collect(),
            false => unseen,
        };
        actions.extend(self.banned_listed(&checked, now));
        actions
    }
}
