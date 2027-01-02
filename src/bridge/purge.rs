use std::collections::{HashSet, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::answer_style::{decimals, plural, thousands};
use super::cards::unix;
use super::coleweight_gains::MONTH;
use super::commands::kick::KICK;
use super::guild_commands::Outcome;
use super::guild_data::GuildDataState;
use super::last_seen::Presence;
use super::officer_actions::{Asker, Officer, OfficerAction};
use super::officer_replies::Reply;
use super::purge_page::PurgeView;
use super::rank_reach::RANK_UNKNOWN;
use super::send_queue::LineId;
use super::shown_name::ShownName;
use super::{Action, Core, PlayerUuid};

const REASON: &str = "Did not meet the stay conditions";
const UNCHECKED: &str = "Stopped, because the stay conditions can't be checked now.";

#[derive(Default)]
pub(super) struct Purge {
    pub(super) run: Option<PurgeRun>,
}

// The list that waits for the admin's confirmation.
pub(super) struct Review {
    // Each member's UUID and row.
    pub(super) members: Vec<(PlayerUuid, String)>,
    // The listed members whom the admin leaves out of the kicks.
    pub(super) spared: HashSet<PlayerUuid>,
    // Members whom no condition can judge yet, by name.
    pub(super) no_data: Vec<(NoData, ShownName)>,
    // Members whom the last seen condition would judge gone, but not without the times
    // in which the bridge couldn't see the guild.
    pub(super) offline: usize,
    pub(super) page: usize,
}

// Why no condition can judge a member yet.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum NoData {
    NotSeen,
    // A pending name, which has no UUID yet.
    NoPlayer,
    // Only guild experience judges now.
    NoExperience,
}

impl Review {
    pub(super) fn to_kick(&self) -> impl Iterator<Item = PlayerUuid> {
        let listed = self.members.iter().map(|(uuid, _)| *uuid);
        listed.filter(|uuid| !self.spared.contains(uuid))
    }
}

// Kicks go out one at a time, so Stop leaves the rest in the guild. Members by UUID.
pub(super) struct PurgeRun {
    panel: NonZeroU64,
    admin: Officer,
    left: VecDeque<PlayerUuid>,
    // The member whose kick waits to go out or for Hypixel's reply.
    pub(super) current: Option<PlayerUuid>,
    // The line of that kick.
    line: Option<LineId>,
    pub(super) total: usize,
    pub(super) kicked: usize,
    pub(super) failed: Vec<PlayerUuid>,
    // The members who got an inactivity notice or its grace after the review.
    pub(super) away: Vec<PlayerUuid>,
    // The members whom a new list would not hold when their kick was next.
    pub(super) unlisted: Vec<PlayerUuid>,
    pub(super) stopped: Option<&'static str>,
    // An admin pressed Stop, so a kick that Hypixel refuses for speed gets no second try.
    stop_pressed: bool,
}

impl PurgeRun {
    pub(super) fn done(&self) -> bool {
        self.current.is_none() && self.left.is_empty()
    }
}

// Why a member of the run gets no kick.
enum NoKick {
    Away,
    Unlisted,
    // The run ends, for every member who is left.
    Stopped(&'static str),
}

fn days(count: u32) -> Duration {
    Duration::from_secs(u64::from(count) * 86_400)
}

impl Core {
    // The members who fail a stay condition, or why the purge cannot judge them now.
    pub(super) fn purge_list(&self, now: Instant) -> Result<Review, String> {
        if let Some(text) = self.members_refusal() {
            return Err(text.into());
        }
        let stay = &self.settings;
        // Without a key, only the last seen condition applies.
        let (min_experience, new_member_days) = match self.settings.lookups() {
            true => (stay.min_experience(), stay.new_member_days()),
            false => (None, None),
        };
        if stay.last_seen_days().is_none() && min_experience.is_none() {
            return Err("Set a stay condition first.".into());
        }
        if !self.member_list_known() {
            return Err("Still reading the member list. Try again in a moment.".into());
        }
        let reach = self.rank_reach();
        if reach.account().is_none() {
            return Err(RANK_UNKNOWN.into());
        }
        // A purge kicks, so it takes only guild data from the last read.
        let state = match self.guild_data.state() {
            GuildDataState::Old(_) => GuildDataState::Failed,
            state => state,
        };
        if min_experience.or(new_member_days).is_some()
            && let Some(why) = state.waiting()
        {
            let next = match state {
                GuildDataState::Failed | GuildDataState::NoGuild => "Open the page again.",
                _ => "Try again in a moment.",
            };
            return Err(format!("{why} {next}"));
        }
        let wall = self.wall_time(now);
        let since = |at| wall.duration_since(at).unwrap_or_default();
        let mut members = Vec::new();
        let mut no_data = Vec::new();
        let mut offline = 0;
        for member in self.listed_members() {
            // A member who joined after the member list has no known rank, so no protected
            // rank can be ruled out.
            let Some(rank) = member.rank else { continue };
            if !reach.reaches_rank(rank) {
                continue;
            }
            let protected = stay.protected_ranks().contains(rank);
            // No condition can judge a pending member, who has no UUID yet.
            let Some(uuid) = member.uuid else {
                no_data.push((NoData::NoPlayer, member.name));
                continue;
            };
            let facts = self.member_facts(uuid);
            if protected || self.has_notice_or_grace(uuid) || facts.bridge_account {
                continue;
            }
            let experience = facts.experience.filter(|_| min_experience.is_some());
            let new = new_member_days.is_some_and(|count| {
                (facts.days_in_guild(wall)).is_none_or(|days| days < u64::from(count))
            });
            let (seen, never_seen) = match facts.presence {
                Presence::Online => (None, false),
                Presence::Seen(at) => (Some(at), false),
                Presence::NotSeen => (None, true),
            };
            let first_listed = self.first_listed(uuid).filter(|_| never_seen);
            let limit = stay.last_seen_days().map(days);
            let gone = (limit.zip(seen.or(first_listed)))
                .is_some_and(|(limit, at)| self.away_since(at, now) > limit);
            // The first listed time counts only once it puts the member on the list.
            let by_last_seen = limit.is_some() && (!never_seen || (gone && !new));
            if !by_last_seen && experience.is_none() {
                let why = match limit {
                    Some(_) => NoData::NotSeen,
                    None => NoData::NoExperience,
                };
                no_data.push((why, member.name));
                continue;
            }
            if new {
                continue;
            }
            let idle = min_experience
                .zip(experience)
                .is_some_and(|(least, experience)| experience < u64::from(least));
            if !gone && !idle {
                if (limit.zip(seen)).is_some_and(|(limit, at)| since(at) > limit) {
                    offline += 1;
                }
                continue;
            }
            let mut row = format!("{} · {rank}", member.name);
            if let Some(at) = seen {
                row.push_str(&format!(" · seen <t:{}:R>", unix(at)));
            }
            if let Some(at) = first_listed.filter(|_| gone) {
                row.push_str(&format!(" · not seen since <t:{}:D>", unix(at)));
            }
            if let Some(experience) = experience {
                row.push_str(&format!(
                    " · {} guild experience in 7 days",
                    thousands(experience)
                ));
            }
            if let Some(gain) = self.member_gain(uuid, MONTH) {
                row.push_str(&format!(
                    " · {} Coleweight in {}",
                    decimals(gain.amount),
                    plural(gain.days.into(), "day")
                ));
            }
            members.push((uuid, row));
        }
        members.sort_by_key(|(uuid, _)| self.shown_name(uuid).plain().to_ascii_lowercase());
        no_data.sort_by_key(|(_, name)| name.sort_key());
        Ok(Review {
            members,
            spared: HashSet::new(),
            no_data,
            offline,
            page: 0,
        })
    }

    fn has_notice_or_grace(&self, uuid: PlayerUuid) -> bool {
        self.link_of_uuid(uuid).is_some_and(|link| {
            self.inactivity_notice(link.discord).is_some()
                || self.inactivity_notices.in_grace(link.discord)
        })
    }

    pub(super) fn start_purge(
        &mut self,
        panel: NonZeroU64,
        asker: Asker,
        now: Instant,
    ) -> Vec<Action> {
        // Each kick keeps the level that the purge worked out at its start.
        let admin = match self.pass_level(&KICK, asker, &[], Reply::Purge, None) {
            Ok((admin, _)) => admin,
            Err(refused) => return refused,
        };
        let view = self.panels.view_mut::<PurgeView>(panel);
        let Some(review) = view.and_then(|view| view.review.take()) else {
            return vec![];
        };
        let left: VecDeque<PlayerUuid> = review.to_kick().collect();
        self.purge.run = Some(PurgeRun {
            panel,
            admin,
            total: left.len(),
            left,
            current: None,
            line: None,
            kicked: 0,
            failed: Vec::new(),
            away: Vec::new(),
            unlisted: Vec::new(),
            stopped: None,
            stop_pressed: false,
        });
        self.purge_next(now)
    }

    fn purge_next(&mut self, now: Instant) -> Vec<Action> {
        let Some(run) = self.purge.run.as_mut().filter(|run| run.current.is_none()) else {
            return vec![];
        };
        let Some(uuid) = run.left.pop_front() else {
            return vec![];
        };
        if let Err(why) = self.may_kick(uuid, now) {
            self.left_out(uuid, why);
            return self.purge_next(now);
        }
        let Some(run) = self.purge.run.as_mut() else {
            return vec![];
        };
        run.current = Some(uuid);
        let admin = run.admin.clone();
        let player = self.shown_name(&uuid);
        let line = self.cut_kick_line(player.plain(), uuid, REASON);
        let kick = OfficerAction {
            of_purge: true,
            ..OfficerAction::kick(player.plain(), uuid, REASON, line, admin)
        };
        self.pass_gates(kick, Reply::Purge, now)
    }

    // The review can be minutes old, and a kick can't be undone.
    fn may_kick(&self, uuid: PlayerUuid, now: Instant) -> Result<(), NoKick> {
        if !self.connections.minecraft() {
            return Err(NoKick::Stopped(
                "Stopped, because the bridge disconnected from Hypixel.",
            ));
        }
        if self.guild_asked_about().is_some() {
            return Err(NoKick::Stopped(
                "Stopped, because the bridge account is in another guild.",
            ));
        }
        if self.guild_list_cut() {
            return Err(NoKick::Stopped(
                "Stopped, because Hybridge can't read the whole member list of the guild.",
            ));
        }
        if self.guild_unconfirmed() {
            return Err(NoKick::Stopped(
                "Stopped, because Hybridge doesn't know which guild the bridge account is in.",
            ));
        }
        if self.has_notice_or_grace(uuid) {
            return Err(NoKick::Away);
        }
        let review = (self.purge_list(now)).map_err(|_| NoKick::Stopped(UNCHECKED))?;
        if !review.members.iter().any(|(member, _)| *member == uuid) {
            return Err(NoKick::Unlisted);
        }
        if self.last_seen.in_gap() {
            return Err(NoKick::Stopped(UNCHECKED));
        }
        Ok(())
    }

    fn left_out(&mut self, uuid: PlayerUuid, why: NoKick) {
        let Some(run) = &mut self.purge.run else {
            return;
        };
        match why {
            NoKick::Away => run.away.push(uuid),
            NoKick::Unlisted => run.unlisted.push(uuid),
            NoKick::Stopped(why) => {
                run.left.clear();
                run.stopped = Some(why);
            }
        }
    }

    pub(super) fn purge_kick_queued(&mut self, line: LineId) {
        if let Some(run) = &mut self.purge.run {
            run.line = Some(line);
        }
    }

    // The event can change the answer for the member whose kick waits in the send queue, so this
    // runs right before the queue sends a line.
    pub(super) fn recheck_waiting_kick(&mut self, now: Instant) -> Vec<Action> {
        let Some((uuid, _)) = self.waiting_kick() else {
            return vec![];
        };
        if self.purge.run.as_ref().is_some_and(|run| run.stop_pressed) {
            self.take_back_kick();
            return vec![];
        }
        let Err(why) = self.may_kick(uuid, now) else {
            return vec![];
        };
        self.take_back_kick();
        self.left_out(uuid, why);
        self.purge_next(now)
    }

    fn waiting_kick(&self) -> Option<(PlayerUuid, LineId)> {
        let run = self.purge.run.as_ref()?;
        let line = run.line.filter(|line| self.runner.waits_to_go_out(*line))?;
        Some((run.current?, line))
    }

    // A kick that went out stays, because Hypixel still answers it.
    fn take_back_kick(&mut self) {
        let Some((_, line)) = self.waiting_kick() else {
            return;
        };
        self.withdraw(line);
        if let Some(run) = &mut self.purge.run {
            run.current = None;
            run.line = None;
        }
    }

    pub(super) fn stop_pressed(&mut self) {
        self.stop_purge("Stopped.");
        if let Some(run) = &mut self.purge.run {
            run.stop_pressed = true;
        }
        self.take_back_kick();
    }

    pub(super) fn purge_answered(
        &mut self,
        kick: OfficerAction,
        outcome: Outcome,
        now: Instant,
    ) -> Vec<Action> {
        let success = matches!(outcome, Outcome::Answered(_));
        let at = self.wall_time(now);
        let mut actions = vec![kick.outcome_entry(outcome, self.guild_ranks(), at)];
        if let Some(run) = self.purge.run.as_mut() {
            let current = run.current.take();
            if success {
                run.kicked += 1;
            } else {
                run.failed.extend(current);
            }
        }
        actions.extend(self.purge_next(now));
        actions
    }

    fn stop_purge(&mut self, why: &'static str) {
        if let Some(run) = self.purge.run.as_mut().filter(|run| !run.done()) {
            run.left.clear();
            run.stopped = Some(why);
        }
    }

    // Without its panel, the purge has no Stop button.
    pub(super) fn purge_closed(&mut self, panel: NonZeroU64) {
        if self
            .purge
            .run
            .as_ref()
            .is_some_and(|run| run.panel == panel)
        {
            self.stop_purge("Stopped, because the panel closed.");
        }
    }
}
