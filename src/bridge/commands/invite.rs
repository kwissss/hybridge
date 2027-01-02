use std::time::Duration;

use super::guild::{
    Credited, Done, Guild, GuildInput, LineError, RankChange, Reply, Second, names_player, officer,
    plain, player,
};
use super::replies::lacks_permission;
use super::{Argument, Definition, Kind, PLAYER_OR_MENTION};
use crate::bridge::Mark;
use crate::bridge::cards::{GREEN, unix};
use crate::bridge::directory::{Missing, Player};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::GameLine;
use crate::bridge::line_parser::Subject;
use crate::bridge::member_list::Membership;
use crate::bridge::officer_answers::{HypixelAnswer, Refusal, bold_player, reason_fact};
use crate::bridge::{Core, answer_style};

// The notice of an invite names no one who acted.
pub const INVITE: Definition = officer(
    "invite",
    "Invite",
    "Invite a player to the guild",
    &[
        PLAYER_OR_MENTION,
        Argument {
            name: "rank",
            description: "Their rank once they join",
            max_length: 32,
            required: false,
            kind: Kind::Rank,
        },
    ],
    Guild {
        explain: invite_explained,
        success: |answer| (invited_text(answer), GREEN),
        refusal: not_invited,
        credit: Credited::Nobody,
        invites: true,
        prefix: true,
        rank: Some(RankChange::OnJoining),
        player_check: Some(invitable),
        done: Some(Done::Entry {
            header: "Player invited",
            icon: Mark::JoinRequest,
            color: GREEN,
        }),
        permission: Some(GamePermission::Invite),
        second: Second::Rank,
        ..plain("g invite", invite_line, invited)
    },
);

// A member or a banned player would only waste the invite.
fn invitable(core: &Core, player: &Player) -> Result<(), Refusal> {
    let Player { uuid, name } = player;
    let member = match core.membership(*uuid) {
        Membership::In => true,
        Membership::Outside | Membership::MaybeRenamed => false,
        // Without the member list's answer, a member's last seen time shows that they are in
        // the guild.
        Membership::Unknown => core.last_seen.has(*uuid),
    };
    if member {
        return Err(Refusal::about("", player, ALREADY_MEMBER));
    }
    let Some(ban) = core.bans.of(*uuid) else {
        return Ok(());
    };
    let ends = match ban.until {
        Some(until) => format!("until <t:{}:f>", unix(until)),
        None => "without an end".into(),
    };
    let logged = format!(
        "{name} is banned {ends}. Lift the ban with /unban to invite them. Reason: {}",
        OutsideText::from(&ban.reason)
    );
    let banned = format!(
        "{} is banned {ends}.\n{}",
        bold_player(Some(*uuid), name.plain()),
        reason_fact(&ban.reason)
    );
    let hint = "-# If you want to invite them, lift the ban with `/unban` first.";
    Err(Refusal::new(logged, vec![banned, hint.into()]))
}

// Hypixel's lines about an invite.
const IN_OTHER_GUILD: &str = " is already in another guild!";
const IN_THIS_GUILD: &str = " is already in your guild!";
const HAS_INVITE: &str = "You've already invited ";
const BLOCKS_INVITES: &str = "You cannot invite this player to your guild!";
const GUILD_FULL: &str = "Your guild is full!";
const INVITED: &str = "You invited ";
const INVITED_OFFLINE: &str = "You sent an offline invite to ";

fn invite_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::checked(format!("g invite {}", player(input)?)))
}

fn invited(reply: &Reply) -> bool {
    names_player(reply, &Subject::AfterMarker, &[INVITED, INVITED_OFFLINE])
}

// Hypixel's invite lasts this long, for an offline player once they come online.
pub(in crate::bridge) const INVITE_LASTS: Duration = Duration::from_secs(5 * 60);

pub(in crate::bridge) fn offline_invite(player: &str) -> String {
    let lasts = answer_style::duration(INVITE_LASTS);
    format!("Invited {player}. They're offline, and have {lasts} to accept once they're on.")
}

const ALREADY_MEMBER: &str = " is already in the guild.";

fn invited_text(answer: &HypixelAnswer) -> Option<String> {
    let online = " to your guild. They have 5 minutes to accept.";
    if let Some(player) = answer.named_between(INVITED, online) {
        return Some(format!(
            "Hybridge invited {player}. They have 5 minutes to accept."
        ));
    }
    let offline = "! They will have 5 minutes to accept once they come online!";
    let player = answer.named_between(INVITED_OFFLINE, offline)?;
    Some(format!(
        "Hybridge invited {player}, but they're offline. They have 5 minutes to accept after \
         they log in."
    ))
}

fn not_invited(answer: &HypixelAnswer) -> Option<String> {
    let line = answer.line;
    let before = |marker: &str| {
        let (player, _) = line.split_once(marker)?;
        Some(answer.named(player).unwrap_or_else(|| answer.player()))
    };
    if let Some(player) = before(IN_OTHER_GUILD) {
        Some(format!(
            "{player} is in another guild. They must leave it before you can invite them."
        ))
    } else if let Some(player) = before(IN_THIS_GUILD) {
        Some(format!("{player}{ALREADY_MEMBER}"))
    } else if let Some((_, rest)) = line.split_once(HAS_INVITE) {
        let (player, _) = rest.split_once(" to your guild!").unwrap_or((rest, ""));
        let player = answer.named(player).unwrap_or_else(|| answer.player());
        Some(format!(
            "{player} already has an invite. Wait until they accept it or it expires."
        ))
    } else if line.contains(BLOCKS_INVITES) {
        Some(format!(
            "{} blocks guild invites. Ask them to allow invites in their Hypixel social settings.",
            answer.player()
        ))
    } else if line.contains(GUILD_FULL) {
        Some("The guild is full. Make room before you invite another player.".into())
    } else if lacks_permission(line) {
        Some(
            "The guild rank of the bridge account can't invite players. Give the rank that \
             permission in the game."
                .into(),
        )
    } else {
        None
    }
}

fn invite_explained(player: &str, reply: String) -> String {
    let lasts = answer_style::duration(INVITE_LASTS);
    let has = |marker: &str| reply.contains(marker);
    if has(INVITED) {
        format!("Invited {player}, who has {lasts} to accept.")
    } else if has(INVITED_OFFLINE) {
        offline_invite(player)
    } else if has(IN_OTHER_GUILD) {
        format!("{player} is in another guild. They must leave it first.")
    } else if has(IN_THIS_GUILD) {
        format!("{player}{ALREADY_MEMBER}")
    } else if has(HAS_INVITE) {
        format!("{player} already has an invite. Wait for them to accept it.")
    } else if has(BLOCKS_INVITES) {
        format!(
            "{player} blocks guild invites. Ask them to allow them in their Hypixel social \
             settings."
        )
    } else if has("Can't find a player by the name of") {
        Missing::NoPlayer.text(player)
    } else if has(GUILD_FULL) {
        "The guild is full. Make room before the next invite.".into()
    } else if lacks_permission(&reply) {
        "The bridge account's guild rank can't invite. Give it that permission in the game.".into()
    } else {
        reply
    }
}
