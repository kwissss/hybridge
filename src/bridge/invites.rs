use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::audit_entries::moderation_entry;
use super::discord_text::OutsideText;

use super::chat_line::ClassifiedLine;
use super::commands::guild;
use super::directory::Player;
use super::game_permissions::GamePermission;
use super::officer_actions::{Lookup, OfficerAction, Work};
use super::runner::{GuildCommand, Outcome, entry_reply};
use super::{Action, Core, Part, PlayerUuid, Rank};

// Hypixel keeps an offline invite until the player comes online, which the bridge cannot see,
// so it keeps the officer as long as a waitlist offer holds a slot.
const OFFLINE_INVITE_KEPT: Duration = Duration::from_secs(24 * 3600);

// The guild invites that officers sent through the bridge, so the join notice names them.
#[derive(Default)]
pub struct Invites {
    // By the player's UUID.
    sent: HashMap<PlayerUuid, SentInvite>,
    // As the store held them at start, with the time left, until the first event gives a time.
    pending: Vec<Invite>,
}

impl Invites {
    pub fn new(pending: Vec<Invite>) -> Self {
        Self {
            pending,
            ..Self::default()
        }
    }
}

// An invite that Hypixel took, as the store keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Invite {
    // The invited player.
    pub uuid: PlayerUuid,
    pub officer: NonZeroU64,
    pub rank: Option<Rank>,
    // The time left of Hypixel's invite.
    pub left: Duration,
}

// An invite that Hypixel took.
pub(super) struct SentInvite {
    // The officer's Discord user ID.
    pub(super) officer: NonZeroU64,
    // The end of Hypixel's invite.
    until: Instant,
    // The rank that the player gets on joining.
    pub(super) rank: Option<Rank>,
}

impl Core {
    pub(super) fn start_invites(&mut self, now: Instant) {
        for invite in std::mem::take(&mut self.invites.pending) {
            let sent = SentInvite {
                officer: invite.officer,
                until: now + invite.left,
                rank: invite.rank,
            };
            self.invites.sent.insert(invite.uuid, sent);
        }
    }

    fn save_invites(&self, now: Instant) -> Action {
        let mut invites: Vec<Invite> = (self.invites.sent.iter())
            .filter(|(_, sent)| sent.until > now)
            .map(|(uuid, sent)| Invite {
                uuid: *uuid,
                officer: sent.officer,
                rank: sent.rank.clone(),
                left: sent.until - now,
            })
            .collect();
        invites.sort_by_key(|invite| invite.uuid);
        Action::Save(Part::Invites(invites))
    }

    pub(super) fn keep_invite(
        &mut self,
        action: &OfficerAction,
        outcome: &Outcome,
        now: Instant,
    ) -> Option<Action> {
        let (Work::Invite { rank, .. }, Lookup::Found(uuid), Outcome::Answered(reply)) =
            (&action.work, &action.lookup, outcome)
        else {
            return None;
        };
        let kept = match *reply == guild::offline_invite(&action.player) {
            true => OFFLINE_INVITE_KEPT,
            false => guild::INVITE_LASTS,
        };
        let sent = &mut self.invites.sent;
        sent.retain(|_, sent| sent.until > now);
        let invite = SentInvite {
            officer: action.officer.asker.id,
            until: now + kept,
            rank: rank.clone(),
        };
        sent.insert(*uuid, invite);
        Some(self.save_invites(now))
    }

    // The invite that the player took, once, whose rank goes out at once, and the save of the
    // invites left. An expired invite goes too, with no rank.
    pub(super) fn take_invite_and_give_rank(
        &mut self,
        player: &Player,
        now: Instant,
    ) -> Option<(Option<SentInvite>, Action)> {
        let invite = self.invites.sent.remove(&player.uuid)?;
        let (uuid, player) = (player.uuid, player.name.plain());
        if now >= invite.until {
            return Some((None, self.save_invites(now)));
        }
        if let Some(rank) = &invite.rank {
            self.run_in_game(InviteRank {
                line: self.guild_line(&guild::SETRANK, player, rank.as_str()),
                player: player.into(),
                uuid,
                officer: invite.officer,
                rank: rank.clone(),
            });
        }
        Some((Some(invite), self.save_invites(now)))
    }
}

// The rank of an officer's invite, once the player joined.
struct InviteRank {
    line: String,
    player: String,
    uuid: PlayerUuid,
    officer: NonZeroU64,
    rank: Rank,
}

impl GuildCommand for InviteRank {
    fn line(&self) -> String {
        self.line.clone()
    }

    fn kind(&self) -> &'static str {
        guild::of(&guild::SETRANK).kind
    }

    fn read(
        &self,
        line: &ClassifiedLine,
        account: Option<&str>,
        own_join: bool,
    ) -> Option<Outcome> {
        entry_reply(&guild::SETRANK, &self.player, line, account, own_join)
    }

    fn permission(&self) -> Option<GamePermission> {
        guild::of(&guild::SETRANK).permission
    }

    // A failed rank leaves the player at the guild's default rank, which an officer fixes by
    // hand.
    fn answered(self: Box<Self>, _: &mut Core, outcome: Outcome, _: Instant) -> Vec<Action> {
        let Self {
            player,
            uuid,
            officer,
            rank,
            ..
        } = *self;
        let given = matches!(outcome, Outcome::Answered(_));
        let (mut reply, color) = outcome.reply();
        let title = match given {
            true => "Rank changed",
            false => {
                reply = format!(
                    "{} {player} keeps the guild's default rank. Give {} with /setrank.",
                    reply.plain(),
                    rank.as_str()
                )
                .into();
                guild::SETRANK.title
            }
        };
        let facts = [
            ("Player", OutsideText::from(&player).to_string()),
            ("Invited by", format!("<@{officer}>")),
            ("Rank", rank.to_string()),
        ];
        vec![moderation_entry(
            title,
            &reply.to_string(),
            color,
            Some(uuid),
            &facts,
        )]
    }
}
