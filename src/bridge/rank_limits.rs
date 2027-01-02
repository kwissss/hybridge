use std::time::Instant;

use super::commands::Level;
use super::commands::demote::DEMOTE;
use super::commands::guild::RankChange;
use super::directory::Player;
use super::discord_text::OutsideText;
use super::guild_ranks::{Place, Rank};
use super::officer_actions::{Lookup, Officer, OfficerAction, Work};
use super::officer_answers::Refusal;
use super::officer_replies::Reply;
use super::rank_reach::RANK_UNKNOWN;
use super::shown_name::ShownName;
use super::{Action, Core};

const NO_RANK: &str = "You can't give ranks without a guild rank or a role with a rank ceiling.";
const NO_RANK_TO_ACT: &str =
    "You can't kick, mute, or ban members without a guild rank or a role with a rank ceiling.";
const LIST_FAILED: &str = "The bridge couldn't read the member list. Try again in a minute.";

// The rank change that an officer asked for, until it passes the rank limit.
pub(super) struct RankAsked {
    pub(super) change: &'static RankChange,
    // The second argument as the officer wrote it, which names the rank of a setrank or an
    // invite. Empty for a promotion or a demotion.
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
    Refused(Refusal),
}

impl Core {
    pub(super) fn refused(
        &mut self,
        action: &OfficerAction,
        reply: Reply,
        refusal: impl Into<Refusal>,
    ) -> Vec<Action> {
        let refusal = refusal.into();
        let audit = action.refused_entry(&refusal.logged);
        let answer = self.refuse_officer(reply, refusal);
        answer.into_iter().chain([audit]).collect()
    }

    // The gate of the rank limit, which every command that gives a rank, and an officer's
    // kick, mute, or ban, passes. An invite takes the guild's spelling of its rank.
    pub(super) fn pass_rank_limit(
        &mut self,
        mut action: OfficerAction,
        reply: Reply,
    ) -> Result<(OfficerAction, Reply), Vec<Action>> {
        let Some(asked) = action.rank.take() else {
            return Ok((action, reply));
        };
        match self.rank_given(&action, &asked) {
            Ok((given, lower)) => {
                // A setrank to a lower rank is a demotion.
                if lower {
                    action.approval = self.approval(&DEMOTE, action.officer.level);
                    action.lower_rank = given;
                } else if let Work::Invite { rank, .. } = &mut action.work {
                    *rank = given;
                }
                return Ok((action, reply));
            }
            Err(Blocked::Refused(refusal)) => return Err(self.refused(&action, reply, refusal)),
            Err(Blocked::List) => {}
        }
        action.rank = Some(asked);
        let (deferred, reply) = reply.waits();
        self.rank_waits.listing.push((action, reply));
        Err(deferred.into_iter().collect())
    }

    // The guild's spelling of the rank that the action gives, for a rank that the officer
    // named, and whether the rank is lower than the member's.
    fn rank_given(
        &self,
        action: &OfficerAction,
        asked: &RankAsked,
    ) -> Result<(Option<Rank>, bool), Blocked> {
        if *asked.change == RankChange::OnJoining && asked.named.is_empty() {
            return Ok((None, false));
        }
        let kept = *asked.change == RankChange::Kept;
        // A ban of a player outside the guild acts on no member.
        let outside = match action.lookup {
            Lookup::Found(uuid) => self.membership(uuid).treat_as_outsider(),
            _ => false,
        };
        if kept && outside {
            return Ok((None, false));
        }
        if !self.member_list_known() {
            return Err(Blocked::List);
        }
        let ranks = self.guild_ranks();
        let refuse = |text: String| Blocked::Refused(text.into());
        let reach = self.rank_reach();
        let account = reach.account().ok_or_else(|| refuse(RANK_UNKNOWN.into()))?;
        let beyond_reach = || {
            refuse(format!(
                "The bridge account can only give ranks below its own, {}.",
                ranks.rank(account)
            ))
        };
        let below_account = ranks.below(account).ok_or_else(beyond_reach)?;
        let no_rank = if kept { NO_RANK_TO_ACT } else { NO_RANK };
        let limit = self
            .rank_limit(&action.officer, below_account)
            .ok_or_else(|| refuse(no_rank.into()))?;
        let current = match asked.change {
            RankChange::OnJoining => None,
            _ => {
                let Lookup::Found(uuid) = &action.lookup else {
                    unreachable!("a rank change passes the player's UUID gate first")
                };
                let about = |before: &str, after: &str| {
                    let player = Player {
                        uuid: *uuid,
                        name: ShownName::new(&action.player),
                    };
                    Blocked::Refused(Refusal::about(before, &player, after))
                };
                let place = self.member_place(*uuid).ok_or_else(|| {
                    about("", "'s guild rank is not known yet. Try again in a minute.")
                })?;
                if place > limit {
                    return Err(about(
                        &format!(
                            "You can only change members at {} or below. ",
                            ranks.rank(limit)
                        ),
                        &format!(" is {}.", ranks.rank(place)),
                    ));
                }
                Some(place)
            }
        };
        if kept {
            return Ok((None, false));
        }
        let given = match (asked.change, current) {
            (RankChange::Up, Some(place)) => ranks.above(place),
            (RankChange::Down, Some(place)) => ranks.below(place),
            _ => Some(
                ranks
                    .place(&Rank::from(asked.named.as_str()))
                    .ok_or_else(|| {
                        refuse(format!(
                            "The guild has no rank named {}.",
                            OutsideText::from(&asked.named)
                        ))
                    })?,
            ),
        };
        // Hypixel answers a demotion of a member at the lowest rank itself.
        let Some(given) = given else {
            return Ok((None, false));
        };
        if !reach.reaches(given) {
            return Err(beyond_reach());
        }
        if given > limit {
            return Err(refuse(format!(
                "You can give at most {}.",
                ranks.rank(limit)
            )));
        }
        let named = matches!(asked.change, RankChange::OnJoining | RankChange::Named);
        let lower = current.is_some_and(|place| given < place);
        Ok((named.then(|| ranks.rank(given).clone()), lower))
    }

    // The highest rank that the officer may give and change. Admins have no limit but the
    // bridge account's rank, which Hypixel holds to. An officer gives at most the rank below
    // their own guild rank, or the highest rank ceiling of their roles, whichever is higher.
    // None for an officer with neither.
    fn rank_limit(&self, officer: &Officer, below_account: Place) -> Option<Place> {
        if officer.level >= Level::Admin {
            return Some(below_account);
        }
        let ranks = self.guild_ranks();
        let own = self
            .links
            .of_discord(officer.asker.id)
            .and_then(|link| self.member_place(link.uuid))
            .and_then(|own| ranks.below(own));
        let ceiling = self
            .rank_ceiling(&officer.asker.roles)
            .and_then(|rank| ranks.place(rank));
        own.into_iter()
            .chain(ceiling)
            .max()
            .map(|limit| limit.min(below_account))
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
            .flat_map(|(action, reply)| self.refused(&action, reply, LIST_FAILED))
            .collect()
    }
}
