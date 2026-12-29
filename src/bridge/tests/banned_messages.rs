use super::bans::ban;
use super::invites::{in_channel, prefix_invite};
use super::moderation::{OFFICER, officer_slash};
use super::player_links::link;
use super::*;

// Steve is banned and linked to the Discord member.
fn linked_to(member: u64, until: Option<SystemTime>) -> Kept {
    Kept {
        links: vec![link(member, "Steve")],
        bans: vec![ban("griefing", until)],
        ..knows_steve()
    }
}

// The link of the Discord author of `message`.
const AUTHOR: u64 = 9;

fn red_card(text: &str) -> Card {
    Card::new(RED, None, vec![text.into()], Vec::new())
}

fn reply(text: &str) -> Action {
    in_channel(red_card(text))
}

const BANNED: &str = "Alice, Steve is banned from the guild, so this message didn't reach the game. Ask an officer about the ban.";

#[test]
fn a_banned_players_linked_account_does_not_reach_either_chat() {
    for channel in [GUILD_CHANNEL, OFFICER_CHANNEL] {
        let (mut core, now) = ready_core_with(linked_to(AUTHOR, None));
        let sent = |id: u64| {
            Event::DiscordMessage(Box::new(DiscordMessage {
                id: NonZeroU64::new(id).unwrap(),
                channel,
                ..message("hi")
            }))
        };
        let react = |id: u64| Action::AddReaction {
            channel,
            message: NonZeroU64::new(id).unwrap(),
            emoji: ReactionEmoji::Unicode("❌"),
        };
        let first = Action::Reply {
            channel,
            message: NonZeroU64::new(1001).unwrap(),
            card: red_card(BANNED),
        };
        let actions = core.handle(sent(1001), now);
        assert_eq!(actions, [react(1001), first], "{channel}");
        assert_eq!(sends_over_time(&mut core, actions, now), [], "{channel}");
        let soon = now + Duration::from_secs(599);
        let actions = without_saves(core.handle(sent(1002), soon));
        assert_eq!(without_sends(actions), [react(1002)], "{channel}");
    }
}

#[test]
fn a_banned_players_commands_with_the_prefix_do_not_run() {
    let (mut core, now) = settled_core_with(linked_to(AUTHOR, None));
    assert_eq!(
        core.handle(discord("Alice", "!online"), now),
        [rejected(MESSAGE_ID), reply(BANNED)]
    );
    let (mut core, now) = settled_core_with(linked_to(OFFICER.get(), None));
    assert_eq!(
        core.handle(prefix_invite("Alex", &[OFFICER_ROLE]), now),
        [rejected(MESSAGE_ID), reply(BANNED)]
    );
}

#[test]
fn messages_and_commands_work_again_after_unban() {
    let (mut core, now) = settled_core_with(linked_to(AUTHOR, None));
    core.handle(discord("Alice", "hi"), now);
    core.handle(officer_slash("unban", &["Steve"], "t1"), now);
    assert_eq!(core.handle(discord("Alice", "hi"), now), [gc("Alice: hi")]);
    let actions = core.handle(discord("Alice", "!online"), now);
    let sent = sends_over_time(&mut core, actions, now);
    assert!(
        sent.contains(&Action::SendInGame(ONLINE_QUERY.into())),
        "{sent:?}"
    );
}

#[test]
fn messages_and_commands_work_again_once_the_ban_ends() {
    // An hour after the core is ready, which is at wall(3).
    let kept = || linked_to(AUTHOR, Some(wall(3603)));
    let (mut core, now) = settled_core_with(kept());
    let before = now + Duration::from_secs(3599);
    let actions = core.handle(discord("Alice", "hi"), before);
    let text = "Alice, Steve is banned from the guild until <t:1700003603:f>, so this message didn't reach the game. Ask an officer about the ban.";
    assert!(actions.contains(&reply(text)), "{actions:?}");
    for (content, line) in [("hi", "gc Alice: hi"), ("!online", "gc Alice: !online")] {
        // The message itself is the first event after the end.
        let (mut core, now) = settled_core_with(kept());
        let end = now + Duration::from_secs(3600);
        let actions = core.handle(discord("Alice", content), end);
        assert!(!actions.contains(&rejected(MESSAGE_ID)), "{actions:?}");
        let sent = sends_over_time(&mut core, actions, end);
        assert!(sent.contains(&Action::SendInGame(line.into())), "{sent:?}");
        assert_eq!(
            sent.contains(&Action::SendInGame(ONLINE_QUERY.into())),
            content == "!online",
            "{sent:?}"
        );
    }
}

#[test]
fn a_ban_of_another_player_or_without_a_link_blocks_nothing() {
    let unlinked = Kept {
        links: Vec::new(),
        ..linked_to(AUTHOR, None)
    };
    let another = Kept {
        bans: vec![Ban {
            uuid: POLARBLUNK,
            ..ban("griefing", None)
        }],
        ..linked_to(AUTHOR, None)
    };
    for (label, kept) in [("unlinked", unlinked), ("another player", another)] {
        let (mut core, now) = settled_core_with(kept);
        assert_eq!(
            core.handle(discord("Alice", "hi"), now),
            [gc("Alice: hi")],
            "{label}"
        );
    }
}
