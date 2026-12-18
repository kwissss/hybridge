use std::collections::VecDeque;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::answer_style::thousands;
use super::commands::moderation::{ModerationRequest, audit};
use super::embeds::{escaped, unix};
use super::last_seen::Presence;
use super::panel_pages::Area;
use super::runner::{Outcome, Owner};
use super::{Action, Core};

const REASON: &str = "Did not meet the stay conditions";

// The stay conditions and protected ranks that the purge reads. None turns a condition off.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StayConditions {
    // At most this many days since the member was last seen.
    pub last_seen_days: Option<u32>,
    // At least this much guild experience in the last 7 days.
    pub min_experience: Option<u32>,
    // A member who joined fewer days ago is never on the list.
    pub new_member_days: Option<u32>,
    pub protected_ranks: Vec<String>,
}

#[derive(Default)]
pub(super) struct Purge {
    pub(super) review: Option<Review>,
    pub(super) run: Option<PurgeRun>,
}

// The list that waits for the admin's confirmation.
pub(super) struct Review {
    // Each member's name and row.
    pub(super) members: Vec<(String, String)>,
    // Members whom no condition can judge, such as without a last seen time or guild data.
    pub(super) unseen: usize,
    pub(super) page: usize,
}

// Kicks go out one at a time, so Stop leaves the rest in the guild.
pub(super) struct PurgeRun {
    panel: NonZeroU64,
    admin: NonZeroU64,
    admin_name: String,
    left: VecDeque<String>,
    // The member whose kick waits for Hypixel's reply.
    pub(super) current: Option<String>,
    pub(super) total: usize,
    pub(super) kicked: usize,
    pub(super) failed: Vec<String>,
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
        let stay = &self.settings.stay;
        // Without a key, only the last seen condition applies.
        let (min_experience, new_member_days) = match self.settings.lookups {
            true => (stay.min_experience, stay.new_member_days),
            false => (None, None),
        };
        if stay.last_seen_days.is_none() && min_experience.is_none() {
            return Err("Set a stay condition first.");
        }
        if !self.roster_known() {
            return Err("The member list is not read yet. Wait a moment, then try again.");
        }
        let guild = match (min_experience.or(new_member_days), self.api_guild()) {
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
        for (name, rank) in self.roster_members() {
            // A member who joined after the member list has no known rank, so no protected
            // rank can be ruled out.
            let Some(rank) = rank else { continue };
            let protected = stay
                .protected_ranks
                .iter()
                .any(|protected| protected.eq_ignore_ascii_case(rank));
            let away = self
                .link_of_player(name)
                .is_some_and(|link| self.inactivity_notice(link.discord).is_some());
            if protected || away || self.bridge_account.is(name) {
                continue;
            }
            let api = guild.and(self.api_member(name));
            let presence = self.presence(name);
            let judged = (stay.last_seen_days.is_some() && !matches!(presence, Presence::NotSeen))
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
                .last_seen_days
                .zip(seen)
                .is_some_and(|(count, at)| since(at) > days(count));
            let idle = min_experience
                .zip(api)
                .is_some_and(|(least, member)| member.experience < u64::from(least));
            if !gone && !idle {
                continue;
            }
            let mut row = format!("**{}** · {rank}", escaped(name));
            if let Some(at) = seen {
                row.push_str(&format!(" · seen <t:{}:R>", unix(at)));
            }
            if let Some(member) = api.filter(|_| min_experience.is_some()) {
                row.push_str(&format!(
                    " · {} guild experience in 7 days",
                    thousands(member.experience)
                ));
            }
            members.push((name.clone(), row));
        }
        members.sort_by_key(|(name, _)| name.to_ascii_lowercase());
        Ok(Review {
            members,
            unseen,
            page: 0,
        })
    }

    pub(super) fn start_purge(
        &mut self,
        panel: NonZeroU64,
        admin: NonZeroU64,
        admin_name: String,
    ) -> Vec<Action> {
        let Some(review) = self.purge.review.take() else {
            return vec![];
        };
        let left: VecDeque<String> = review.members.into_iter().map(|(name, _)| name).collect();
        self.purge.run = Some(PurgeRun {
            panel,
            admin,
            admin_name,
            total: left.len(),
            left,
            current: None,
            kicked: 0,
            failed: Vec::new(),
            stopped: None,
        });
        self.purge_next()
    }

    fn purge_next(&mut self) -> Vec<Action> {
        let connected = self.connections.minecraft();
        let Some(run) = self.purge.run.as_mut().filter(|run| run.current.is_none()) else {
            return vec![];
        };
        if !connected && !run.left.is_empty() {
            run.left.clear();
            run.stopped = Some("Stopped, because the bridge lost its connection to Hypixel.");
        }
        let Some(player) = run.left.pop_front() else {
            return vec![];
        };
        run.current = Some(player.clone());
        let (admin, admin_name) = (run.admin, run.admin_name.clone());
        let line = self.kick_line(&player, REASON);
        let kick = ModerationRequest::kick(&player, REASON, line, admin, admin_name, String::new());
        let reader = kick.reader();
        self.run_in_game(kick.line.clone(), reader, Owner::Purge(kick));
        vec![]
    }

    pub(super) fn purge_answered(
        &mut self,
        kick: ModerationRequest,
        outcome: Outcome,
    ) -> Vec<Action> {
        let success = matches!(outcome, Outcome::Answered(_));
        let (reply, color) = outcome.reply();
        let mut actions = vec![audit(&kick, &reply, color)];
        if let Some(run) = self.purge.run.as_mut() {
            run.current = None;
            if success {
                run.kicked += 1;
            } else {
                run.failed.push(kick.player);
            }
        }
        actions.extend(self.purge_next());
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
