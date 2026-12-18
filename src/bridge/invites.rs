use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::commands::{failure_embed, guild, result_embed};
use super::directory::{Missing, Player, Unknown, Waiting};
use super::embeds::{Embed, RED, unix};
use super::officer_actions::{Invitee, OfficerAction, Reply, Work};
use super::runner::{Outcome, Owner};
use super::{Action, Core, Part};

// Hypixel keeps an offline invite until the player comes online, which the bridge cannot see,
// so it keeps the officer as long as a waitlist offer holds a slot.
const OFFLINE_INVITE_KEPT: Duration = Duration::from_secs(24 * 3600);

// The guild invites that officers sent through the bridge, so the join notice names them.
#[derive(Default)]
pub struct Invites {
    // By the player's UUID.
    sent: HashMap<String, SentInvite>,
    // As the store held them at start, with the time left, until the first event gives a time.
    pending: Vec<Invite>,
    // An invite, and where its answer goes.
    pub(super) finding: Waiting<(Box<OfficerAction>, Reply)>,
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
    pub uuid: String,
    pub officer: NonZeroU64,
    pub rank: Option<String>,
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
    pub(super) rank: Option<String>,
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
                uuid: uuid.clone(),
                officer: sent.officer,
                rank: sent.rank.clone(),
                left: sent.until - now,
            })
            .collect();
        invites.sort_by(|a, b| a.uuid.cmp(&b.uuid));
        Action::Save(Part::Invites(invites))
    }

    // The gate of an invite that waits for the player directory.
    pub(super) fn find_invite_uuid(
        &mut self,
        action: OfficerAction,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        let (deferred, reply) = reply.deferred();
        let player = action.player.clone();
        self.invites
            .finding
            .push(&player, (Box::new(action), reply));
        deferred
            .into_iter()
            .chain(self.find_uuid(&player, now))
            .collect()
    }

    // A member or a banned player would only waste the invite, so it does not go out.
    pub(super) fn invite_found(
        &mut self,
        mut action: OfficerAction,
        reply: Reply,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        let refuse = |action: &OfficerAction, reply: Reply, text: &str| {
            let answer = reply.answer(failure_embed(action.definition.title, text));
            answer
                .into_iter()
                .chain([action.audit(text, RED)])
                .collect()
        };
        let Player { uuid, name } = match found {
            Ok(player) => player,
            Err(Unknown {
                missing: Missing::Unavailable,
                ..
            }) => {
                let Work::Invite { invitee, .. } = &mut action.work else {
                    unreachable!("only an invite waits in invites.finding")
                };
                *invitee = Invitee::Unavailable;
                return self.pass_gates(action, reply, now);
            }
            Err(unknown) => return refuse(&action, reply, &unknown.text()),
        };
        // Without a member list, a member's last seen time shows that they are in the guild.
        let member = self
            .roster_lists(&uuid)
            .unwrap_or_else(|| self.last_seen.has(&uuid));
        if member {
            return refuse(&action, reply, &guild::already_member(&name));
        }
        if let Some(ban) = self.bans.of(&uuid) {
            let ends = match ban.until {
                Some(until) => format!("until <t:{}:f>", unix(until)),
                None => "without an end".into(),
            };
            let text = format!(
                "{name} is banned {ends}. Lift the ban with /unban to invite them. Reason: {}",
                ban.reason
            );
            return refuse(&action, reply, &text);
        }
        let line = self.guild_line(action.definition, &name, "");
        action.player = name;
        if let Work::Invite {
            line: old, invitee, ..
        } = &mut action.work
        {
            *old = line;
            *invitee = Invitee::Found(uuid);
        }
        self.pass_gates(action, reply, now)
    }

    pub(super) fn keep_invite(
        &mut self,
        action: &OfficerAction,
        outcome: &Outcome,
        now: Instant,
    ) -> Option<Action> {
        let (
            Work::Invite {
                invitee: Invitee::Found(uuid),
                rank,
                ..
            },
            Outcome::Answered(reply),
        ) = (&action.work, outcome)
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
            officer: action.officer.id,
            until: now + kept,
            rank: rank.clone(),
        };
        sent.insert(uuid.clone(), invite);
        Some(self.save_invites(now))
    }

    // The invite that the player took, once, whose rank goes out at once, and the save of the
    // invites left.
    pub(super) fn take_invite_and_give_rank(
        &mut self,
        player: &str,
        now: Instant,
    ) -> Option<(SentInvite, Action)> {
        let uuid = self.uuid_of(player)?.to_string();
        let invite = self.invites.sent.remove(&uuid)?;
        if now >= invite.until {
            return None;
        }
        if let Some(rank) = &invite.rank {
            let owner = Owner::InviteRank {
                player: player.into(),
                officer: invite.officer,
                rank: rank.clone(),
            };
            self.run_on_own(&guild::SETRANK, player, rank, owner);
        }
        Some((invite, self.save_invites(now)))
    }
}

// A failed rank leaves the player at the guild's default rank, which an officer fixes by
// hand.
pub(super) fn invite_rank_audit(
    player: String,
    officer: NonZeroU64,
    rank: &str,
    outcome: Outcome,
) -> Action {
    let given = matches!(outcome, Outcome::Answered(_));
    let (mut reply, color) = outcome.reply();
    if !given {
        reply =
            format!("{reply} {player} keeps the guild's default rank. Give {rank} with /setrank.");
    }
    Action::audit(Embed {
        fields: vec![
            ("Player".into(), player),
            ("Invited by".into(), format!("<@{officer}>")),
            ("Rank".into(), rank.into()),
            ("Reply".into(), reply),
        ],
        ..result_embed(guild::SETRANK.title, "", color)
    })
}
