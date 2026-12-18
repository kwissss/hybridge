use super::auto_links::STEVE;
use super::members_page::BRIDGE_ACCOUNT;
use super::moderation::{audit, deferred_privately, officer_slash, result};
use super::*;

// From research of Hypixel's replies to /g invite, not captured, because the test guild has no
// second account to invite.
const INVITED: &str = "You invited [VIP] Steve to your guild. They have 5 minutes to accept.";
const INVITED_OFFLINE: &str = "You sent an offline invite to [VIP] Steve! They will have 5 minutes to accept once they come online!";

// The player directory knows Steve and the bridge account, but neither has a last seen time.
fn named() -> Kept {
    Kept {
        player_names: [(STEVE, "Steve"), (BRIDGE_ACCOUNT, "KRISTIAAAAAAAAAN")]
            .into_iter()
            .map(|(uuid, name)| PlayerName {
                uuid: uuid.into(),
                name: name.into(),
                at: wall(0),
            })
            .collect(),
        ..Kept::default()
    }
}

fn invite(core: &mut Core, player: &str, now: Instant) -> Vec<Action> {
    core.handle(officer_slash("invite", &[player], "t1"), now)
}

#[test]
fn each_answer_to_an_invite_gets_a_clear_reply() {
    let cases = [
        (
            "research: online",
            "Steve",
            INVITED,
            "Invited Steve, who has 5m to accept.",
            GREEN,
        ),
        (
            "research: offline",
            "Steve",
            INVITED_OFFLINE,
            "Invited Steve, who is offline and has 5m to accept after they come online.",
            GREEN,
        ),
        (
            "research: in another guild",
            "Steve",
            "[VIP] Steve is already in another guild!",
            "Steve is in another guild and must leave it before they can join.",
            RED,
        ),
        (
            "captured: already in this guild",
            "KRISTIAAAAAAAAAN",
            "[VIP+] KRISTIAAAAAAAAAN is already in your guild!",
            "KRISTIAAAAAAAAAN is already in the guild.",
            RED,
        ),
        (
            "research: already invited",
            "Steve",
            "You've already invited [VIP] Steve to your guild! Wait for them to accept!",
            "Steve already has an invite. Wait for them to accept it.",
            RED,
        ),
        (
            "research: invites turned off",
            "Steve",
            "You cannot invite this player to your guild!",
            "Steve does not take guild invites. Ask them to allow guild invites in their Hypixel social settings.",
            RED,
        ),
        (
            "unknown player, in the captured form",
            "Steve",
            "Can't find a player by the name of 'Steve'",
            "No player is named Steve.",
            RED,
        ),
        (
            "research: full guild",
            "Steve",
            "Your guild is full!",
            "The guild is full. Make room before the next invite.",
            RED,
        ),
        (
            "research: no permission",
            "Steve",
            "You do not have permission to invite players!",
            "The bridge account's guild rank cannot invite players. Give the rank that permission in the game.",
            RED,
        ),
        (
            "research: no permission for guild commands",
            "Steve",
            "Your guild rank does not have permission to use this!",
            "The bridge account's guild rank cannot invite players. Give the rank that permission in the game.",
            RED,
        ),
        (
            "unknown answer",
            "Steve",
            "You must be the Guild Master to use that command",
            "You must be the Guild Master to use that command",
            RED,
        ),
    ];
    for (label, player, answer, reply, color) in cases {
        let (mut core, now) = ready_core_with(named());
        assert_eq!(
            invite(&mut core, player, now),
            [
                deferred_privately("t1"),
                Action::SendInGame(format!("g invite {player}")),
            ],
            "{label}"
        );
        let command = format!("/invite {player}");
        assert_eq!(
            core.handle(line(answer), now)[..2],
            [
                result("t1", "Invite", reply, color),
                audit("Invite", &command, reply, color),
            ],
            "{label}"
        );
    }
}
