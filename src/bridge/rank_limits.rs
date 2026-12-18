use std::time::Instant;

use super::cards::RED;
use super::commands::guild::RankChange;
use super::commands::{Level, failure_card};
use super::member_list::ListWanted;
use super::officer_actions::{Lookup, Officer, OfficerAction, Reply, Work};
use super::{Action, Core};

const NO_RANK: &str = "You can't give ranks without a guild rank or a role with a rank ceiling.";
const LIST_FAILED: &str = "The bridge couldn't read the member list. Try again in a minute.";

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
}

enum Blocked {
    List,
    Refused(String),
}

pub(super) fn refused(action: &OfficerAction, reply: Reply, text: &str) -> Vec<Action> {
    let answer = reply.answer(failure_card(action.definition.title, text));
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
    ) -> Result<(OfficerAction, Reply), Vec<Action>> {
        let Some(asked) = action.rank.take() else {
            return Ok((action, reply));
        };
        match self.rank_given(&action, &asked) {
            Ok(given) => {
                if let Work::Invite { rank, .. } = &mut action.work {
                    *rank = given;
                }
                return Ok((action, reply));
            }
            Err(Blocked::Refused(text)) => return Err(refused(&action, reply, &text)),
            Err(Blocked::List) => {}
        }
        action.rank = Some(asked);
        let (deferred, reply) = reply.deferred();
        self.want_member_list(ListWanted::Any);
        self.rank_waits.listing.push((action, reply));
        Err(deferred.into_iter().collect())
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
        if !self.member_list_known() {
            return Err(Blocked::List);
        }
        let ranks = self.guild_ranks();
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
                let Lookup::Found(uuid) = &action.lookup else {
                    unreachable!("a rank change passes the player's UUID gate first")
                };
                let place = self
                    .listed_rank(*uuid)
                    .and_then(|rank| ranks.place(rank))
                    .ok_or_else(|| {
                        refuse(format!(
                            "{player}'s guild rank is not known yet. Try again in a minute."
                        ))
                    })?;
                if place < limit {
                    return Err(refuse(format!(
                        "You can only change members at {} or below. {player} is {}.",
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
                "The bridge account can only give ranks below its own, {}.",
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
        let ranks = self.guild_ranks();
        let own = self
            .links
            .of_discord(officer.id)
            .and_then(|link| self.listed_rank(link.uuid))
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

    pub(super) fn account_place(&self) -> Option<usize> {
        let rank = self.listed_rank(self.bridge_account.uuid()?)?;
        self.guild_ranks().place(rank)
    }

    // The highest place below the bridge account's rank, or below Guild Master while its rank
    // is not known.
    pub(super) fn below_account(&self) -> usize {
        self.account_place().map_or(1, |own| own + 1)
    }

    // The ranks that the bridge account can give, highest first.
    pub(super) fn ranks_to_give(&self) -> Vec<String> {
        let ranks = self.guild_ranks().names();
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
}
