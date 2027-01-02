// With relay.only_linked, only a member with a link writes in the game.
use super::bans::ban;
use super::coleweight::{GOOD, coleweight, coleweight_on};
use super::interaction_answers::slash_with;
use super::invites::in_channel;
use super::link_answers::unlinked_hint;
use super::live_answers::told;
use super::mute_sync::mute;
use super::player_links::{id, link};
use super::reaction_bridge::{Bridge, POST, WAIT, results, steve_known};
use super::*;

fn only_linked(on: bool) -> Settings {
    settings().with_only_linked(on)
}

// The author of `message` is member 9. Steve is in no member list of these tests, so he is outside
// the guild.
fn linked(member: u64) -> Kept {
    Kept {
        links: vec![link(member, "Steve")],
        ..knows_steve()
    }
}

fn hint_with(first: &str) -> Action {
    let text = format!(
        "{first}To link, run /link here, then type `!link <code>` in guild chat. Not in the \
         guild? Run /link with your Minecraft name. It checks your Hypixel profile for your \
         Discord name."
    );
    in_channel(Card {
        buttons: vec![Button {
            id: "link-code".into(),
            label: "Get a link code",
            kind: ButtonKind::Grey,
            emoji: None,
            disabled: false,
        }],
        ..answer("Link", &text, YELLOW)
    })
}

fn refusal() -> Action {
    hint_with("Alice, link your Minecraft account first. This message didn't reach the game.\n")
}

#[test]
fn a_message_of_a_member_without_a_link_does_not_reach_either_chat() {
    for channel in [GUILD_CHANNEL, OFFICER_CHANNEL] {
        let sent = |on| {
            let (mut core, now) = settled_core_with(only_linked(on));
            let event = Event::DiscordMessage(Box::new(DiscordMessage {
                channel,
                ..message("hi")
            }));
            let actions = core.handle(event, now);
            let replies = actions.iter().filter(|a| matches!(a, Action::Reply { .. }));
            let replies = replies.count();
            (sends_over_time(&mut core, actions, now), replies)
        };
        let start = if channel == GUILD_CHANNEL { "gc" } else { "oc" };
        assert_eq!(sent(true), (vec![], 1), "{channel}");
        assert_eq!(
            sent(false),
            (vec![Action::SendInGame(format!("{start} Alice: hi"))], 0),
            "{channel}"
        );
    }
}

#[test]
fn the_reply_comes_once_in_ten_minutes_and_the_reaction_each_time() {
    let (mut core, now) = settled_core_with(only_linked(true));
    let mut kept_out = |seconds: u64| {
        let at = now + Duration::from_secs(seconds);
        without_sends(without_saves(core.handle(discord("Alice", "hi"), at)))
    };
    assert_eq!(kept_out(0), [rejected(MESSAGE_ID), refusal()]);
    assert_eq!(kept_out(599), [rejected(MESSAGE_ID)]);
    assert_eq!(kept_out(600), [rejected(MESSAGE_ID), refusal()]);
}

#[test]
fn the_reply_escapes_the_members_display_name() {
    let (mut core, now) = settled_core_with(only_linked(true));
    let actions = core.handle(discord("*Al_ice*", "hi"), now);
    let first =
        "\\*Al\\_ice\\*, link your Minecraft account first. This message didn't reach the game.\n";
    assert_eq!(actions, [rejected(MESSAGE_ID), hint_with(first)]);
}

#[test]
fn a_linked_member_outside_the_guild_can_write_also_while_the_name_is_not_known() {
    let unnamed = Kept {
        links: vec![link(9, "Steve")],
        ..Kept::default()
    };
    for kept in [linked(9), unnamed] {
        let (mut core, now) = settled_core_with((only_linked(true), kept));
        assert_eq!(core.handle(discord("Alice", "hi"), now), [gc("Alice: hi")]);
    }
}

#[test]
fn a_reply_of_a_member_without_a_link_stays_out_with_the_setting() {
    for (on, member, expected) in [
        (true, 9, vec![gc("Alice [to] Bob: hi")]),
        (true, 8, vec![]),
        (false, 8, vec![gc("Alice [to] Bob: hi")]),
    ] {
        let (mut core, now) = settled_core_with((only_linked(on), linked(member)));
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            reply_to: Some(Reply {
                author: user("Bob"),
                user: id(8),
                bridge_post: None,
                message: MESSAGE_ID,
            }),
            ..message("hi")
        }));
        let actions = core.handle(event, now);
        assert_eq!(sends_over_time(&mut core, actions, now), expected);
    }
}

// A ban and a mute hold for the accounts that were linked while they ran.
#[test]
fn a_ban_and_a_mute_go_before_the_missing_link() {
    let banned = Kept {
        bans: vec![Ban {
            accounts: [id(9)].into(),
            ..ban("griefing", None)
        }],
        ..knows_steve()
    };
    let muted = Kept {
        mutes: vec![mute(STEVE, 3600, &[9])],
        ..knows_steve()
    };
    for (kept, expected) in [(banned, "is banned"), (muted, "is muted")] {
        let (mut core, now) = settled_core_with((only_linked(true), kept));
        let actions = core.handle(discord("Alice", "hi"), now);
        assert!(
            (actions.iter()).any(|action| matches!(action, Action::Reply { card, .. }
                if card.sections[0].contains(expected))),
            "{actions:?}"
        );
    }
}

#[test]
fn a_command_with_the_prefix_answers_only_in_the_bridge_channel() {
    let (mut core, now) = settled_core_with(only_linked(true));
    let actions = core.handle(discord("Alice", "!pick Dungeons, Slayer"), now);
    assert_eq!(actions[..2], [rejected(MESSAGE_ID), refusal()]);
    assert_eq!(
        told(shown_over_time(&mut core, actions, now)),
        (String::new(), "**Alice**, I pick **Dungeons**.".into())
    );
    let (mut core, now) = settled_core_with(only_linked(false));
    let actions = core.handle(discord("Alice", "!pick Dungeons, Slayer"), now);
    assert_eq!(
        told(shown_over_time(&mut core, actions, now)),
        (
            "gc Alice, I pick Dungeons.".into(),
            "**Alice**, I pick **Dungeons**.".into()
        )
    );
}

#[test]
fn an_answer_after_a_lookup_goes_only_to_the_bridge_channel() {
    let line = "Steve (Banana) has 728 Coleweight (#17,745, top 13.33%).";
    for (on, expected) in [(true, String::new()), (false, format!("gc {line}"))] {
        let settings = coleweight_on().with_only_linked(on);
        let (mut core, now) = settled_core_with((settings, knows_steve()));
        let asked = core.handle(discord("Alice", "!coleweight Steve"), now);
        shown_over_time(&mut core, asked, now);
        let later = now + Duration::from_secs(6);
        let actions = core.handle(fetched(coleweight(STEVE), GOOD), later);
        let (sent, post) = told(shown_over_time(&mut core, actions, later));
        assert_eq!(sent, expected);
        assert_eq!(post.replace("**", ""), line);
    }
}

#[test]
fn link_and_unlink_get_the_reaction_and_only_the_usual_hint() {
    for command in ["!link", "!unlink"] {
        let (mut core, now) = settled_core_with(only_linked(true));
        let actions = core.handle(discord("Alice", command), now);
        assert_eq!(
            actions,
            [rejected(MESSAGE_ID), in_channel(unlinked_hint())],
            "{command}"
        );
        assert_eq!(sends_over_time(&mut core, actions, now), [], "{command}");
    }
    let (mut core, now) = settled_core_with(only_linked(false));
    let actions = core.handle(discord("Alice", "!link"), now);
    assert!(actions.contains(&gc("Alice: !link")), "{actions:?}");
    assert!(
        actions.contains(&in_channel(unlinked_hint())),
        "{actions:?}"
    );
    assert!(!actions.contains(&rejected(MESSAGE_ID)), "{actions:?}");
}

#[test]
fn a_boop_goes_out_and_its_answer_stays_on_discord() {
    for on in [true, false] {
        let (mut core, now) = settled_core_with(only_linked(on));
        let actions = core.handle(discord("Alice", "!boop alex"), now);
        let sent = sends_over_time(&mut core, actions, now);
        let boop = Action::SendInGame("boop alex".into());
        let typed = gc("Alice: !boop alex");
        let expected = if on { vec![boop] } else { vec![typed, boop] };
        assert_eq!(sent, expected);
        let later = now + Duration::from_secs(6);
        let actions = core.handle(line(super::boop::BOOPED), later);
        let (sent, post) = told(shown_over_time(&mut core, actions, later));
        assert_eq!(sent, if on { "" } else { "gc Booped Alex." });
        assert_eq!(post, "Booped Alex.");
    }
}

#[test]
fn an_officer_command_with_the_prefix_runs_as_before() {
    let run = |on| {
        let (mut core, now) = settled_core_with(only_linked(on));
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            roles: vec![id(OFFICER_ROLE)],
            ..message("!invite Steve")
        }));
        let mut actions = core.handle(event, now);
        actions.extend(core.handle(super::player_links::mojang("Steve"), now));
        assert!(!actions.contains(&rejected(MESSAGE_ID)), "{actions:?}");
        sends_over_time(&mut core, actions, now)
    };
    assert_eq!(run(true), [Action::SendInGame(format!("g invite {STEVE}"))]);
    assert_eq!(run(true), run(false));
}

// Member 7 uses the slash command.
#[test]
fn a_slash_command_of_a_member_without_a_link_answers_only_on_discord() {
    let lines = || {
        vec![
            gc("Alice: /pick Dungeons, Slayer"),
            gc("Alice, I pick Dungeons."),
        ]
    };
    let cases = [
        (true, linked(8), vec![]),
        (true, linked(7), lines()),
        (false, linked(8), lines()),
    ];
    for (on, kept, expected) in cases {
        let (mut core, now) = settled_core_with((only_linked(on), kept));
        let event = slash_with(GUILD_CHANNEL, "pick", &["Dungeons, Slayer"]);
        let actions = core.handle(event, now);
        let card = ("Alice, I pick Dungeons.".into(), GREEN);
        assert_eq!(super::fun::plain_card(&actions), card);
        assert_eq!(sends_over_time(&mut core, actions, now), expected);
    }
}

fn reacting(on: bool, change: impl FnOnce(Kept) -> Kept) -> Bridge {
    let kept = change(Kept {
        links: vec![link(9, "Alex")],
        ..steve_known()
    });
    let mut bridge = Bridge::new((only_linked(on), kept));
    bridge.steve_says(0, Chat::Guild, POST);
    bridge
}

#[test]
fn a_reaction_of_a_member_without_a_link_brings_no_line_and_no_reply() {
    let mut bridge = reacting(true, |kept| kept);
    for ms in [0, 100] {
        let reacted = bridge.fire(ms, 7);
        assert_eq!(results(&reacted), [ReactionResult::Unlinked]);
        assert_eq!(reacted.len(), 1, "{reacted:?}");
    }
    assert_eq!(ReactionResult::Unlinked.name(), "unlinked");
    assert_eq!(results(&bridge.fire(200, 9)), [ReactionResult::Started]);
    assert_eq!(
        results(&bridge.fire(300, 7)),
        [ReactionResult::Unlinked],
        "no part of the others"
    );
    assert_eq!(
        bridge.sends(400, WAIT + 500),
        [gc("Member 9 [to] Steve: reacted :fire:")]
    );
    let mut off = reacting(false, |kept| kept);
    assert_eq!(results(&off.fire(0, 7)), [ReactionResult::Started]);
}

#[test]
fn a_reaction_still_counts_once_the_member_has_a_link() {
    let mut bridge = reacting(true, |kept| kept);
    bridge.fire(0, 7);
    bridge.handle(
        100,
        super::accounts::forcelink(3, &[ADMIN_ROLE], "7", "Alex"),
    );
    assert_eq!(results(&bridge.fire(200, 7)), [ReactionResult::Started]);
}

#[test]
fn a_ban_and_a_mute_name_the_reaction_before_the_missing_link() {
    let mut muted = reacting(true, |kept| Kept {
        links: Vec::new(),
        mutes: vec![mute(ALEX, 3600, &[9])],
        ..kept
    });
    assert_eq!(results(&muted.fire(0, 9)), [ReactionResult::Muted]);
    let mut banned = reacting(true, |kept| Kept {
        links: Vec::new(),
        bans: vec![Ban {
            uuid: ALEX,
            accounts: [id(9)].into(),
            ..ban("griefing", None)
        }],
        ..kept
    });
    assert_eq!(results(&banned.fire(0, 9)), [ReactionResult::Banned]);
}
