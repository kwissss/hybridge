use std::fmt;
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
fn invitable(core: &Core, player: &Player) -> Result<(), String> {
    let Player { uuid, name } = player;
    let member = match core.membership(*uuid) {
        Membership::In => true,
        Membership::Outside | Membership::MaybeRenamed => false,
        // Without the member list's answer, a member's last seen time shows that they are in
        // the guild.
        Membership::Unknown => core.last_seen.has(*uuid),
    };
    if member {
        return Err(already_member(name));
    }
    let Some(ban) = core.bans.of(*uuid) else {
        return Ok(());
    };
    let ends = match ban.until {
        Some(until) => format!("until <t:{}:f>", unix(until)),
        None => "without an end".into(),
    };
    Err(format!(
        "{name} is banned {ends}. Lift the ban with /unban to invite them. Reason: {}",
        OutsideText::from(&ban.reason)
    ))
}

fn invite_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::checked(format!("g invite {}", player(input)?)))
}

fn invited(reply: &Reply) -> bool {
    names_player(
        reply,
        &Subject::AfterMarker,
        &["You invited ", "You sent an offline invite to "],
    )
}

// Hypixel's invite lasts this long, for an offline player once they come online.
pub(in crate::bridge) const INVITE_LASTS: Duration = Duration::from_secs(5 * 60);

pub(in crate::bridge) fn offline_invite(player: &str) -> String {
    let lasts = answer_style::duration(INVITE_LASTS);
    format!("Invited {player}. They're offline, and have {lasts} to accept once they're on.")
}

pub(in crate::bridge) fn already_member(player: impl fmt::Display) -> String {
    format!("{player} is already in the guild.")
}

fn invite_explained(player: &str, reply: String) -> String {
    let lasts = answer_style::duration(INVITE_LASTS);
    let has = |marker: &str| reply.contains(marker);
    if has("You invited ") {
        format!("Invited {player}, who has {lasts} to accept.")
    } else if has("You sent an offline invite to ") {
        offline_invite(player)
    } else if has(" is already in another guild!") {
        format!("{player} is in another guild. They must leave it first.")
    } else if has(" is already in your guild!") {
        already_member(player)
    } else if has("You've already invited ") {
        format!("{player} already has an invite. Wait for them to accept it.")
    } else if has("You cannot invite this player to your guild!") {
        format!(
            "{player} blocks guild invites. Ask them to allow them in their Hypixel social \
             settings."
        )
    } else if has("Can't find a player by the name of") {
        Missing::NoPlayer.text(player)
    } else if has("Your guild is full!") {
        "The guild is full. Make room before the next invite.".into()
    } else if lacks_permission(&reply) {
        "The bridge account's guild rank can't invite. Give it that permission in the game.".into()
    } else {
        reply
    }
}
