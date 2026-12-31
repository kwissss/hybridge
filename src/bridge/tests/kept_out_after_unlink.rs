// A ban or a mute holds for each Discord account that was linked to the player while it ran, so an
// unlink does not open the way into the game.
use super::accounts::{forcelink, unlink_slash};
use super::interaction_answers::slash_with;
use super::join_requests::{NOT_BANNED, REQUEST, request_post};
use super::offers::offer;
use super::player_links::{directory_knows, id, link, mojang, press};
use super::rank_limits::slash_as;
use super::reaction_bridge::{Bridge, POST, results, steve_known};
use super::restarts::Folder;
use super::waitlist::{open_waitlist, refused};
use super::*;
use crate::store::Store;

const MUTE: &str = "[MVP++] Boss has muted [VIP] Alex for 1h";

// Discord member 9, who writes in the bridge channel, is linked to Alex, and Steve wrote a line.
fn linked_alex() -> Bridge {
    let mut bridge = Bridge::new(Kept {
        links: vec![link(9, "Alex")],
        ..steve_known()
    });
    bridge.steve_says(0, Chat::Guild, POST);
    bridge
}

fn mute(bridge: &mut Bridge) -> Vec<Action> {
    bridge.handle(0, line(MUTE))
}

fn ban(bridge: &mut Bridge) -> Vec<Action> {
    bridge.handle(0, slash_as("ban", &["Alex", "griefing"], &[ADMIN_ROLE]))
}

type Block = fn(&mut Bridge) -> Vec<Action>;

const BLOCKS: [(ReactionResult, Block); 2] =
    [(ReactionResult::Muted, mute), (ReactionResult::Banned, ban)];

fn pick_from(member: u64) -> Event {
    let mut event = slash_with(GUILD_CHANNEL, "pick", &["Dungeons, Slayer"]);
    if let Event::SlashCommand(slash) = &mut event {
        slash.user = id(member);
        slash.roles = Vec::new();
    }
    event
}

fn message_from(member: u64) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        user: id(member),
        ..message("hi")
    }))
}

// The lines in the game of a message, a slash command, and a reaction of the member.
fn in_the_game(bridge: &mut Bridge, ms: u64, member: u64) -> Vec<Action> {
    let mut sent = Vec::new();
    for event in [message_from(member), pick_from(member)] {
        let actions = bridge.handle(ms, event);
        sent.extend(sends(bridge.shown_back(ms, actions)));
    }
    let actions = bridge.fire(ms, member);
    sent.extend(sends(bridge.shown_back(ms, actions)));
    sent.extend(bridge.sends(ms + 100, ms + 9000));
    sent.retain(|action| {
        matches!(action, Action::SendInGame(line)
            if line.starts_with("gc ") || line.starts_with("oc "))
    });
    sent
}

fn all_three(member: u64) -> [Action; 4] {
    [
        gc("Alice: hi"),
        gc("Alice: /pick Dungeons, Slayer"),
        gc("Alice, I pick Dungeons."),
        gc(&format!("Member {member} [to] Steve: reacted :fire:")),
    ]
}

fn saved_links(actions: &[Action]) -> Option<&Vec<Link>> {
    actions.iter().find_map(|action| match action {
        Action::Save(Part::Links(links)) => Some(links),
        _ => None,
    })
}

type Way = (&'static str, fn() -> Event, fn() -> Vec<Link>);

const WAYS: [Way; 5] = [
    ("/unlink", || unlink_slash(9, "", &[]), Vec::new),
    ("the Unlink button", || press("unlink", 9), Vec::new),
    (
        "!unlink",
        || line("Guild > [VIP] Alex [Member]: !unlink"),
        Vec::new,
    ),
    (
        "an admin's /unlink",
        || unlink_slash(3, "alex", &[ADMIN_ROLE]),
        Vec::new,
    ),
    (
        "a link to another player",
        || forcelink(3, &[ADMIN_ROLE], "9", "Steve"),
        || vec![link(9, "Steve")],
    ),
];

#[test]
fn no_way_out_of_a_link_lets_a_muted_or_banned_member_into_the_game() {
    for (way, event, links) in WAYS {
        for (result, block) in BLOCKS {
            let mut bridge = linked_alex();
            block(&mut bridge);
            let left = bridge.handle(5000, event());
            assert_eq!(saved_links(&left), Some(&links()), "{way}: {left:?}");
            bridge.shown_back(5000, left);
            bridge.sends(5100, 9000);
            assert_eq!(results(&bridge.fire(9000, 9)), [result], "{way}");
            let sent = in_the_game(&mut bridge, 10_000, 9);
            assert_eq!(sent, [], "{result:?}, {way}");
        }
        let mut bridge = linked_alex();
        let left = bridge.handle(5000, event());
        bridge.shown_back(5000, left);
        bridge.sends(5100, 9000);
        let sent = in_the_game(&mut bridge, 10_000, 9);
        assert_eq!(sent, all_three(9), "no ban or mute, {way}");
    }
}

const HOUR: u64 = 3_600_000;

fn unlinked(bridge: &mut Bridge, ms: u64) {
    let left = bridge.handle(ms, unlink_slash(9, "", &[]));
    assert_eq!(saved_links(&left), Some(&vec![]), "{left:?}");
}

#[test]
fn the_member_gets_through_again_once_the_mute_or_ban_ends() {
    fn ban_for_an_hour(bridge: &mut Bridge) -> Vec<Action> {
        let ban = slash_as("ban", &["Alex", "griefing", "1h"], &[ADMIN_ROLE]);
        bridge.handle(0, ban)
    }
    type Case = (&'static str, Block, fn() -> Event, u64);
    let cases: [Case; 4] = [
        ("the mute's time is over", mute, || Event::Tick, HOUR),
        (
            "an unmute",
            mute,
            || line("[MVP++] Boss has unmuted [VIP] Alex"),
            20_000,
        ),
        (
            "the ban's time is over",
            ban_for_an_hour,
            || Event::Tick,
            HOUR,
        ),
        (
            "an unban",
            ban,
            || slash_as("unban", &["Alex"], &[ADMIN_ROLE]),
            20_000,
        ),
    ];
    for (label, block, ends, at) in cases {
        let mut bridge = linked_alex();
        block(&mut bridge);
        unlinked(&mut bridge, 1000);
        assert_eq!(in_the_game(&mut bridge, 9000, 9), [], "{label}");
        bridge.handle(at, ends());
        // After an hour, the line is too old for a reaction.
        let sent = in_the_game(&mut bridge, at, 9);
        assert_eq!(sent[..3], all_three(9)[..3], "{label}");
    }
}

#[test]
fn a_new_mute_keeps_the_accounts_of_a_running_one_only() {
    let mut bridge = linked_alex();
    mute(&mut bridge);
    unlinked(&mut bridge, 1000);
    bridge.handle(HOUR / 2, line(MUTE));
    assert_eq!(in_the_game(&mut bridge, HOUR + 60_000, 9), []);

    let mut bridge = linked_alex();
    mute(&mut bridge);
    unlinked(&mut bridge, 1000);
    bridge.handle(HOUR, line(MUTE));
    let sent = in_the_game(&mut bridge, HOUR + 60_000, 9);
    assert_eq!(sent[..3], all_three(9)[..3]);
}

// Mojang names the player after the line of the mute, and the member can unlink between them.
#[test]
fn a_mute_takes_the_link_of_its_line_while_the_name_waits_for_mojang() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(9, "Alex")],
        ..Kept::default()
    });
    core.handle(line(MUTE), now);
    core.handle(unlink_slash(9, "", &[]), now);
    core.handle(mojang("Alex"), now);
    let actions = core.handle(discord("Alice", "hi"), now);
    assert!(actions.contains(&rejected(MESSAGE_ID)), "{actions:?}");
    assert_eq!(sends_over_time(&mut core, actions, now), []);
}

#[test]
fn each_account_that_was_linked_during_the_mute_or_ban_is_kept_out() {
    for (result, block) in BLOCKS {
        let mut bridge = linked_alex();
        block(&mut bridge);
        bridge.handle(1000, forcelink(3, &[ADMIN_ROLE], "8", "Alex"));
        bridge.handle(2000, unlink_slash(8, "", &[]));
        assert_eq!(results(&bridge.fire(3000, 8)), [result]);
        assert_eq!(in_the_game(&mut bridge, 10_000, 8), [], "{result:?}");
        assert_eq!(in_the_game(&mut bridge, 20_000, 9), [], "{result:?}");
        let other = in_the_game(&mut bridge, 30_000, 6);
        assert_eq!(other, all_three(6), "{result:?}");
    }
}

fn refusal(actions: &[Action]) -> &str {
    (actions.iter())
        .find_map(|action| match action {
            Action::Reply { card, .. } => Some(card.sections[0].as_str()),
            _ => None,
        })
        .expect("a reply")
}

#[test]
fn the_refusal_names_the_current_link_first_and_then_the_ban_or_mute_that_ends_last() {
    fn mute_for(player: &str, hours: u64) -> Event {
        line(&format!(
            "[MVP++] Boss has muted [VIP] {player} for {hours}h"
        ))
    }
    fn ban_for(player: &str, hours: u64) -> Event {
        let hours = format!("{hours}h");
        slash_as("ban", &[player, "griefing", &hours], &[ADMIN_ROLE])
    }
    fn ban_for_good(player: &str, hours: u64) -> Event {
        match player {
            "Alex" => slash_as("ban", &[player, "griefing"], &[ADMIN_ROLE]),
            _ => ban_for(player, hours),
        }
    }
    type For = fn(&str, u64) -> Event;
    let blocks: [(&str, For); 3] = [
        ("mutes", mute_for),
        ("bans", ban_for),
        ("a ban without an end", ban_for_good),
    ];
    for (label, block) in blocks {
        let start = |alex, steve| {
            let mut bridge = linked_alex();
            bridge.handle(0, block("Alex", alex));
            bridge.handle(0, forcelink(3, &[ADMIN_ROLE], "9", "Steve"));
            bridge.handle(0, block("Steve", steve));
            bridge
        };
        let names = |bridge: &mut Bridge, ms, player: &str| {
            let actions = bridge.handle(ms, discord("Alice", "hi"));
            let text = refusal(&actions);
            let named = format!("Alice, {player} is ");
            assert!(text.starts_with(&named), "{label}, {ms}: {text}");
        };
        let mut bridge = start(3, 1);
        names(&mut bridge, 1000, "Steve");
        // The mute or ban of the current link is over.
        names(&mut bridge, HOUR, "Alex");
        let mut bridge = start(3, 1);
        unlinked(&mut bridge, 1000);
        names(&mut bridge, 2000, "Alex");
        if label != "a ban without an end" {
            let mut bridge = start(1, 3);
            unlinked(&mut bridge, 1000);
            names(&mut bridge, 2000, "Steve");
        }
    }
}

fn stored(folder: &Folder, actions: Vec<Action>) -> Kept {
    let store = Store::open(&folder.0.join("hybridge.db")).unwrap();
    for action in actions {
        if let Action::Save(part) = action {
            store.save(&part, wall(4)).unwrap();
        }
    }
    store.kept(wall(5)).unwrap()
}

#[test]
fn the_member_stays_out_after_a_restart() {
    for (result, block) in BLOCKS {
        let folder = Folder::new(&format!("kept-out-{result:?}"));
        let mut bridge = linked_alex();
        let mut actions = block(&mut bridge);
        actions.extend(bridge.handle(1000, forcelink(3, &[ADMIN_ROLE], "8", "Alex")));
        actions.extend(bridge.handle(2000, unlink_slash(8, "", &[])));
        let kept = Kept {
            player_names: directory_knows(&["Steve", "Alex"]),
            ..stored(&folder, actions)
        };
        assert_eq!(kept.links, [], "{result:?}");
        let mut bridge = Bridge::new(kept);
        bridge.steve_says(0, Chat::Guild, POST);
        assert_eq!(in_the_game(&mut bridge, 0, 9), [], "{result:?}");
        assert_eq!(in_the_game(&mut bridge, 10_000, 8), [], "{result:?}");
    }
}

// The bridge stopped between the save of the links and the one of the mutes.
#[test]
fn an_account_that_was_linked_right_before_a_crash_stays_out() {
    for (result, block) in BLOCKS {
        let folder = Folder::new(&format!("linked-before-crash-{result:?}"));
        let mut bridge = linked_alex();
        let mut actions = block(&mut bridge);
        let linked = bridge.handle(1000, forcelink(3, &[ADMIN_ROLE], "8", "Alex"));
        let links = |action: &Action| matches!(action, Action::Save(Part::Links(_)));
        let saved = linked.iter().position(links).unwrap();
        actions.extend(linked.into_iter().take(saved + 1));
        let mut bridge = Bridge::new(Kept {
            player_names: directory_knows(&["Steve", "Alex"]),
            ..stored(&folder, actions)
        });
        bridge.steve_says(0, Chat::Guild, POST);
        bridge.handle(1000, unlink_slash(8, "", &[]));
        assert_eq!(in_the_game(&mut bridge, 2000, 8), [], "{result:?}");
    }
}

const ALT_NOTE: &str = "Their Discord account is also linked to a ban of Alex.";

fn accepts_steve(bridge: &mut Bridge, ms: u64) -> (bool, Vec<Action>) {
    let actions = untagged(bridge.handle(ms, line(REQUEST)));
    (super::auto_accept::accepts(&actions), actions)
}

// Member 9 is linked to Alex, and then to Steve, their other player.
fn auto_accepting_with(block: Block, waitlist: WaitlistState) -> Bridge {
    let mut bridge = Bridge::new((
        settings().with_auto_accept(true).with_lookups(false),
        Kept {
            links: vec![link(9, "Alex")],
            waitlist,
            ..steve_known()
        },
    ));
    block(&mut bridge);
    let linked = bridge.handle(1000, forcelink(3, &[ADMIN_ROLE], "9", "Steve"));
    bridge.shown_back(1000, linked);
    bridge
}

#[test]
fn an_alt_of_a_banned_member_waits_for_the_officers() {
    let mut bridge = auto_accepting_with(ban, WaitlistState::default());
    let (accepted, actions) = accepts_steve(&mut bridge, 5000);
    assert!(!accepted, "{actions:?}");
    let facts = ["🔗 Linked to <@9>.", NOT_BANNED];
    let card = known(request_post("Steve", &facts, ALT_NOTE, true), STEVE);
    assert!(actions.contains(&card), "{actions:?}");

    let held = WaitlistState {
        offers: vec![offer(Duration::from_secs(3600), None)],
        ..WaitlistState::default()
    };
    let mut bridge = auto_accepting_with(ban, held);
    let (accepted, actions) = accepts_steve(&mut bridge, 5000);
    assert!(!accepted, "with an offer: {actions:?}");
}

#[test]
fn a_mute_alone_does_not_stop_auto_accept() {
    let mut bridge = auto_accepting_with(mute, WaitlistState::default());
    let (accepted, actions) = accepts_steve(&mut bridge, 5000);
    assert!(accepted, "{actions:?}");
}

#[test]
fn only_a_ban_keeps_the_members_other_player_off_the_waitlist() {
    let banned = refused("You are banned from the guild, so you can't join the waitlist.");
    for (result, block) in BLOCKS {
        let (settings, kept) = open_waitlist();
        let links = vec![link(9, "Alex")];
        let mut bridge = Bridge::new((settings, Kept { links, ..kept }));
        block(&mut bridge);
        bridge.handle(1000, forcelink(3, &[ADMIN_ROLE], "9", "Steve"));
        let pressed = bridge.handle(5000, press("waitlist:join", 9));
        let expected = result == ReactionResult::Banned;
        assert_eq!(pressed.contains(&banned), expected, "{pressed:?}");
    }
}

// Without the name, the refusal would show the UUID.
#[test]
fn the_name_of_a_muted_player_without_a_link_stays_at_the_start() {
    let old = wall(0) - Duration::from_secs(100 * 86_400);
    let names = directory_knows(&["Alex", "Bob"]);
    let mut core = core_from(Kept {
        mutes: vec![super::mute_sync::mute(ALEX, 3600, &[])],
        player_names: (names.into_iter())
            .map(|name| PlayerName { at: old, ..name })
            .collect(),
        ..Kept::default()
    });
    let started = core.handle(Event::Tick, Instant::now());
    let saved = Action::Save(Part::PlayerNames(RowChanges {
        written: vec![],
        removed: vec![BOB],
    }));
    assert!(started.contains(&saved), "{started:?}");
}
