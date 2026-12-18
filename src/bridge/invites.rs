use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::commands::{Level, failure_embed, guild, result_embed};
use super::directory::{Missing, Player, Unknown, Waiting};
use super::embeds::{Embed, RED, unix};
use super::officer_actions::{Invitee, Officer, OfficerAction, Reply, Work};
use super::runner::{Outcome, Owner};
use super::{Action, Core, Response};

// Hypixel keeps an offline invite until the player comes online, which the bridge cannot see,
// so it keeps the officer as long as a waitlist offer holds a slot.
const OFFLINE_INVITE_KEPT: Duration = Duration::from_secs(24 * 3600);

const NO_RANK_TO_GIVE: &str = "You can invite only with the guild's default rank, because you \
                               have no guild rank and no role with a rank ceiling.";

// The guild invites that officers sent through the bridge, so the join notice names them.
#[derive(Default)]
pub(super) struct Invites {
    // By the player's UUID.
    sent: HashMap<String, SentInvite>,
    // An invite, and where its answer goes.
    pub(super) finding: Waiting<(Box<OfficerAction>, Reply)>,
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
    // The gate of an invite that waits for the player directory.
    pub(super) fn find_invite_uuid(
        &mut self,
        action: OfficerAction,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        let (deferred, reply) = match reply {
            Reply::New(interaction) => (
                Some(Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::Deferred { ephemeral: true },
                }),
                Reply::Deferred(interaction),
            ),
            Reply::Message(origin) => (None, Reply::Message(origin)),
            _ => return vec![],
        };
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

    pub(super) fn keep_invite(&mut self, action: &OfficerAction, outcome: &Outcome, now: Instant) {
        let (
            Work::Invite {
                invitee: Invitee::Found(uuid),
                rank,
                ..
            },
            Outcome::Answered(reply),
        ) = (&action.work, outcome)
        else {
            return;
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
    }

    // The invite that the player took, once, whose rank goes out at once.
    pub(super) fn take_invite_and_give_rank(
        &mut self,
        player: &str,
        now: Instant,
    ) -> Option<SentInvite> {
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
        Some(invite)
    }

    // The guild's spelling of the rank that an invite gives, or why the officer cannot give it.
    // Hypixel refuses /g setrank at or above the bridge account's rank.
    pub(super) fn invite_rank(&mut self, rank: &str, officer: &Officer) -> Result<String, String> {
        if !self.roster_known() {
            self.want_roster();
            return Err("The guild's ranks are not known yet. Try again in a minute.".into());
        }
        let ranks = self.roster_ranks();
        let Some(given) = ranks.place(rank) else {
            return Err(format!("The guild has no rank named {rank}."));
        };
        match self.account_rank().and_then(|own| ranks.place(own)) {
            Some(own) if given > own => {}
            Some(own) => {
                return Err(format!(
                    "The bridge account can give only ranks below its own rank, {}.",
                    ranks.name(own)
                ));
            }
            None => return Err("The bridge account's guild rank is not known yet.".into()),
        }
        if officer.level < Level::Admin {
            match self.highest_rank_to_give(officer) {
                Some(limit) if given >= limit => {}
                Some(limit) => return Err(format!("You can give at most {}.", ranks.name(limit))),
                None => return Err(NO_RANK_TO_GIVE.into()),
            }
        }
        Ok(ranks.name(given).into())
    }

    // The ranks that the bridge account can give, highest first.
    pub(super) fn ranks_to_give(&self) -> Vec<String> {
        let ranks = self.roster_ranks();
        let below = self
            .account_rank()
            .and_then(|own| ranks.place(own))
            .map_or(ranks.names().len(), |own| own + 1);
        ranks.names()[below..].to_vec()
    }

    fn account_rank(&self) -> Option<&str> {
        let account = self.bridge_account.name()?;
        self.roster_rank(self.uuid_of(account)?)
    }

    // The highest rank that an officer may give, as its place in the guild's ranks: the rank
    // below their own guild rank, or the rank ceiling of their roles, whichever is higher.
    fn highest_rank_to_give(&self, officer: &Officer) -> Option<usize> {
        let ranks = self.roster_ranks();
        let position = |rank: &str| ranks.place(rank);
        let own = self
            .links
            .of_discord(officer.id)
            .and_then(|link| self.roster_rank(&link.uuid))
            .and_then(position)
            .map(|own| own + 1)
            .filter(|&below| below < ranks.names().len());
        let ceiling = self.rank_ceiling(&officer.roles).and_then(position);
        own.into_iter().chain(ceiling).min()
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
