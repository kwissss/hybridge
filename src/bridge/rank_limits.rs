use std::time::Instant;

use super::commands::guild::RankChange;
use super::commands::{Level, failure_embed};
use super::directory::{Player, Unknown, Waiting};
use super::embeds::RED;
use super::officer_actions::{Officer, OfficerAction, Reply, Work};
use super::{Action, Core};

const NO_RANK: &str =
    "You can give no guild rank, because you have no guild rank and no role with a rank ceiling.";
const LIST_FAILED: &str = "The bridge could not read the member list. Try again in a minute.";

// The rank change that an officer asked for, until it passes the rank limit.
pub(super) struct RankAsked {
    pub(super) change: &'static RankChange,
    // The rank as the officer wrote it, empty for a promotion or a demotion.
    pub(super) named: String,
}

// Officer actions that wait to be checked against the rank limit.
#[derive(Default)]
pub(super) struct RankWaits {
    // For the member list, which gives the guild's ranks.
    listing: Vec<(OfficerAction, Reply)>,
    // For the UUID of the member whose rank changes.
    pub(super) finding: Waiting<(Box<OfficerAction>, Reply)>,
}

enum Blocked {
    List,
    Member,
    Refused(String),
}

fn refused(action: &OfficerAction, reply: Reply, text: &str) -> Vec<Action> {
    let answer = reply.answer(failure_embed(action.definition.title, text));
    answer
        .into_iter()
        .chain([action.audit(text, RED)])
        .collect()
}

impl Core {
    // The gate of the rank limit, which every command that gives a rank passes. An invite
    // takes the guild's spelling of its rank.
    pub(super) fn pass_rank_limit(
        &mut self,
        mut action: OfficerAction,
        reply: Reply,
        now: Instant,
    ) -> Result<(OfficerAction, Reply), Vec<Action>> {
        let Some(asked) = action.rank.take() else {
            return Ok((action, reply));
        };
        let blocked = match self.rank_given(&action, &asked) {
            Ok(given) => {
                if let Work::Invite { rank, .. } = &mut action.work {
                    *rank = given;
                }
                return Ok((action, reply));
            }
            Err(Blocked::Refused(text)) => return Err(refused(&action, reply, &text)),
            Err(blocked) => blocked,
        };
        action.rank = Some(asked);
        let (deferred, reply) = reply.deferred();
        let mut actions: Vec<Action> = deferred.into_iter().collect();
        match blocked {
            Blocked::List => {
                self.want_roster();
                self.rank_waits.listing.push((action, reply));
            }
            Blocked::Member | Blocked::Refused(_) => {
                let player = action.player.clone();
                let waiting = (Box::new(action), reply);
                self.rank_waits.finding.push(&player, waiting);
                actions.extend(self.find_uuid(&player, now));
            }
        }
        Err(actions)
    }

    // The guild's spelling of the rank that the action gives, for a rank that the officer
    // named.
    fn rank_given(
        &self,
        action: &OfficerAction,
        asked: &RankAsked,
    ) -> Result<Option<String>, Blocked> {
        if *asked.change == RankChange::OnJoining && asked.named.is_empty() {
            return Ok(None);
        }
        if !self.roster_known() {
            return Err(Blocked::List);
        }
        let ranks = self.roster_ranks();
        let refuse = |text: String| Blocked::Refused(text);
        let account = self
            .account_place()
            .ok_or_else(|| refuse("The bridge account's guild rank is not known yet.".into()))?;
        let limit = self
            .rank_limit(&action.officer)
            .ok_or_else(|| refuse(NO_RANK.into()))?;
        let player = &action.player;
        let current = match asked.change {
            RankChange::OnJoining => None,
            _ => {
                let uuid = self.uuid_of(player).ok_or(Blocked::Member)?;
                if self.roster_lists(uuid) != Some(true) {
                    return Err(refuse(format!("{player} is not in the guild.")));
                }
                let place = self
                    .roster_rank(uuid)
                    .and_then(|rank| ranks.place(rank))
                    .ok_or_else(|| {
                        refuse(format!(
                            "{player}'s guild rank is not known yet. Try again in a minute."
                        ))
                    })?;
                if place < limit {
                    return Err(refuse(format!(
                        "You can change only members at {} or below, and {player} is {}.",
                        ranks.name(limit),
                        ranks.name(place)
                    )));
                }
                Some(place)
            }
        };
        let given = match (asked.change, current) {
            (RankChange::Up, Some(place)) => place - 1,
            (RankChange::Down, Some(place)) => place + 1,
            _ => ranks
                .place(&asked.named)
                .ok_or_else(|| refuse(format!("The guild has no rank named {}.", asked.named)))?,
        };
        if given <= account {
            return Err(refuse(format!(
                "The bridge account can give only ranks below its own rank, {}.",
                ranks.name(account)
            )));
        }
        if given < limit {
            return Err(refuse(format!(
                "You can give at most {}.",
                ranks.name(limit)
            )));
        }
        let named = matches!(asked.change, RankChange::OnJoining | RankChange::Named);
        Ok(named.then(|| ranks.name(given).to_string()))
    }

    // The highest rank that the officer may give and change, as its place in the guild's ranks.
    // Admins have no limit but the bridge account's rank, which Hypixel holds to. An officer
    // gives at most the rank below their own guild rank, or the highest rank ceiling of their
    // roles, whichever is higher. None for an officer with neither.
    fn rank_limit(&self, officer: &Officer) -> Option<usize> {
        let below_account = self.account_place()? + 1;
        if officer.level >= Level::Admin {
            return Some(below_account);
        }
        let ranks = self.roster_ranks();
        let own = self
            .links
            .of_discord(officer.id)
            .and_then(|link| self.roster_rank(&link.uuid))
            .and_then(|rank| ranks.place(rank))
            .map(|own| own + 1)
            .filter(|&below| below < ranks.names().len());
        let ceiling = self
            .rank_ceiling(&officer.roles)
            .and_then(|rank| ranks.place(rank));
        own.into_iter()
            .chain(ceiling)
            .min()
            .map(|limit| limit.max(below_account))
    }

    fn account_place(&self) -> Option<usize> {
        let account = self.bridge_account.name()?;
        let rank = self.roster_rank(self.uuid_of(account)?)?;
        self.roster_ranks().place(rank)
    }

    // The ranks that the bridge account can give, highest first.
    pub(super) fn ranks_to_give(&self) -> Vec<String> {
        let ranks = self.roster_ranks().names();
        let below = self.account_place().map_or(ranks.len(), |own| own + 1);
        ranks[below..].to_vec()
    }

    // The actions that waited for the member list.
    pub(super) fn ranks_listed(&mut self, now: Instant) -> Vec<Action> {
        let waiting = std::mem::take(&mut self.rank_waits.listing);
        waiting
            .into_iter()
            .flat_map(|(action, reply)| self.pass_gates(action, reply, now))
            .collect()
    }

    pub(super) fn ranks_not_listed(&mut self) -> Vec<Action> {
        let waiting = std::mem::take(&mut self.rank_waits.listing);
        waiting
            .into_iter()
            .flat_map(|(action, reply)| refused(&action, reply, LIST_FAILED))
            .collect()
    }

    pub(super) fn rank_member_found(
        &mut self,
        action: OfficerAction,
        reply: Reply,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        match found {
            Ok(_) => self.pass_gates(action, reply, now),
            Err(unknown) => refused(&action, reply, &unknown.text()),
        }
    }
}
