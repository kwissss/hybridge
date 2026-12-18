use std::collections::VecDeque;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::answer_style::thousands;
use super::cards::{escaped, unix};
use super::commands::guild::KICK;
use super::last_seen::Presence;
use super::officer_actions::{Asker, Officer, OfficerAction, Reply};
use super::panel_pages::Area;
use super::runner::Outcome;
use super::{Action, Core, PlayerUuid};

const REASON: &str = "Did not meet the stay conditions";

#[derive(Default)]
pub(super) struct Purge {
    pub(super) review: Option<Review>,
    pub(super) run: Option<PurgeRun>,
}

// The list that waits for the admin's confirmation.
pub(super) struct Review {
    // Each member's UUID and row.
    pub(super) members: Vec<(PlayerUuid, String)>,
    // Members whom no condition can judge, such as without a last seen time or guild data.
    pub(super) unseen: usize,
    pub(super) page: usize,
}

// Kicks go out one at a time, so Stop leaves the rest in the guild. Members by UUID.
pub(super) struct PurgeRun {
    panel: NonZeroU64,
    admin: Officer,
    left: VecDeque<PlayerUuid>,
    // The member whose kick waits for Hypixel's reply.
    pub(super) current: Option<PlayerUuid>,
    pub(super) total: usize,
    pub(super) kicked: usize,
    pub(super) failed: Vec<PlayerUuid>,
    pub(super) stopped: Option<&'static str>,
}

impl PurgeRun {
    pub(super) fn done(&self) -> bool {
        self.current.is_none() && self.left.is_empty()
    }
}

fn days(count: u32) -> Duration {
    Duration::from_secs(u64::from(count) * 86_400)
}

impl Core {
    // The members who fail a stay condition, or why the purge cannot judge them now.
    pub(super) fn purge_list(&self, now: Instant) -> Result<Review, &'static str> {
        let stay = &self.settings;
        // Without a key, only the last seen condition applies.
        let (min_experience, new_member_days) = match self.settings.lookups() {
            true => (stay.min_experience(), stay.new_member_days()),
            false => (None, None),
        };
        if stay.last_seen_days().is_none() && min_experience.is_none() {
            return Err("Set a stay condition first.");
        }
        if !self.member_list_known() {
            return Err("The member list is not read yet. Wait a moment, then try again.");
        }
        let guild = match (min_experience.or(new_member_days), self.guild_data.guild()) {
            (None, _) => None,
            (Some(_), Some(Ok(guild))) => Some(guild),
            (Some(_), Some(Err(_))) => {
                return Err(
                    "The Hypixel API did not answer, so the purge cannot check guild experience or join dates. Open the page again.",
                );
            }
            (Some(_), None) => {
                return Err(
                    "The guild data from the Hypixel API is not read yet. Wait a moment, then try again.",
                );
            }
        };
        let wall = self.wall_time(now);
        let since = |at| wall.duration_since(at).unwrap_or_default();
        let mut members = Vec::new();
        let mut unseen = 0;
        // Hypixel lets the bridge account kick only members below its own rank, or below Guild
        // Master while its rank is not known.
        let kickable = self.account_place().map_or(1, |own| own + 1);
        for member in self.listed_members() {
            // A member who joined after the member list has no known rank, so no protected
            // rank can be ruled out.
            let Some(rank) = member.rank else { continue };
            if self
                .guild_ranks()
                .place(rank)
                .is_some_and(|place| place < kickable)
            {
                continue;
            }
            let protected = stay
                .protected_ranks()
                .iter()
                .any(|protected| protected.eq_ignore_ascii_case(rank));
            // No condition can judge a pending member, who has no UUID yet.
            let Some(uuid) = member.uuid else {
                unseen += 1;
                continue;
            };
            let away = self
                .link_of_uuid(uuid)
                .is_some_and(|link| self.inactivity_notice(link.discord).is_some());
            if protected || away || self.bridge_account.is(uuid) {
                continue;
            }
            let api = guild.and(self.guild_data.member(uuid));
            let presence = self.presence(uuid);
            let judged = (stay.last_seen_days().is_some()
                && !matches!(presence, Presence::NotSeen))
                || (min_experience.is_some() && api.is_some());
            if !judged {
                unseen += 1;
                continue;
            }
            if let Some(count) = new_member_days
                && api.is_none_or(|member| since(member.joined) < days(count))
            {
                continue;
            }
            let seen = match presence {
                Presence::Seen(at) => Some(at),
                _ => None,
            };
            let gone = stay
                .last_seen_days()
                .zip(seen)
                .is_some_and(|(count, at)| since(at) > days(count));
            let idle = min_experience
                .zip(api)
                .is_some_and(|(least, member)| member.experience < u64::from(least));
            if !gone && !idle {
                continue;
            }
            let mut row = format!("**{}** · {rank}", escaped(member.name));
            if let Some(at) = seen {
                row.push_str(&format!(" · seen <t:{}:R>", unix(at)));
            }
            if let Some(member) = api.filter(|_| min_experience.is_some()) {
                row.push_str(&format!(
                    " · {} guild experience in 7 days",
                    thousands(member.experience)
                ));
            }
            members.push((uuid, row));
        }
        members.sort_by_key(|(uuid, _)| self.shown_name(uuid).to_ascii_lowercase());
        Ok(Review {
            members,
            unseen,
            page: 0,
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
        let Some(review) = self.purge.review.take() else {
            return vec![];
        };
        let left: VecDeque<PlayerUuid> = review.members.into_iter().map(|(uuid, _)| uuid).collect();
        self.purge.run = Some(PurgeRun {
            panel,
            admin,
            total: left.len(),
            left,
            current: None,
            kicked: 0,
            failed: Vec::new(),
            stopped: None,
        });
        self.purge_next(now)
    }

    fn purge_next(&mut self, now: Instant) -> Vec<Action> {
        let connected = self.connections.minecraft();
        let Some(run) = self.purge.run.as_mut().filter(|run| run.current.is_none()) else {
            return vec![];
        };
        if !connected && !run.left.is_empty() {
            run.left.clear();
            run.stopped = Some("Stopped, because the bridge lost its connection to Hypixel.");
        }
        let Some(uuid) = run.left.pop_front() else {
            return vec![];
        };
        run.current = Some(uuid);
        let admin = run.admin.clone();
        let player = self.shown_name(&uuid).to_string();
        let line = self.kick_line(&player, REASON);
        let kick = OfficerAction::kick(&player, REASON, line, admin);
        self.pass_gates(kick, Reply::Purge, now)
    }

    pub(super) fn purge_answered(
        &mut self,
        kick: OfficerAction,
        outcome: Outcome,
        now: Instant,
    ) -> Vec<Action> {
        let success = matches!(outcome, Outcome::Answered(_));
        let (reply, color) = outcome.reply();
        let mut actions = vec![kick.audit(&reply, color)];
        if let Some(run) = self.purge.run.as_mut() {
            let current = run.current.take();
            if success {
                run.kicked += 1;
            } else {
                run.failed.extend(current);
            }
        }
        actions.extend(self.purge_next(now));
        actions.extend(self.redraw_panels(|area| area == Area::Purge));
        actions
    }

    pub(super) fn stop_purge(&mut self, why: &'static str) {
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
            self.stop_purge("Stopped, because its panel closed.");
        }
    }
}
