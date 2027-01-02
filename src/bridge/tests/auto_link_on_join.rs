// With auto-link, a press on Join of a competition tries to link a member without a link.
use super::accounts::{forcelink, link_slash};
use super::coleweight_rounds::leaderboards_on;
use super::competition_world::{World, november};
use super::guild_key_refusals::{OUTSIDE, refused};
use super::guild_keys::{APPLICATION, GUILD, sent};
use super::link_and_sign_up::{answered, link_first};
use super::player_links::{found, id, link, named, press};
use super::rank_limits::slash_as;
use super::request_limits::throttled;
use super::seen::DISCONNECT;
use super::*;

pub(super) const BOBS: Fetch = Fetch::Player(BOB);
pub(super) const BOB_LINKED: &str =
    "✅\u{2002}Linked you to **Bob**, because your Hypixel profile names this Discord account.";
pub(super) const BOB_SIGNED_UP: &str =
    "**Bob** signed up for **Winter Rush**. It starts <t:1700092800:R>.";

// Winter Rush from the 16th to the 18th, with auto-link on. Alex (7) and Steve (8) are linked, and
// Bob and Carl are not. The place is the start of the IDs of its buttons.
pub(super) fn planned(name: &str) -> (World, String) {
    planned_with(name, leaderboards_on(), "")
}

pub(super) fn planned_with(name: &str, settings: Settings, last_sign_up: &str) -> (World, String) {
    let mut world = World::with(name, settings.with_auto_link(true));
    world.on_page(
        "competitions",
        "competitions:save",
        &["Winter Rush", "2023-11-16", "2023-11-18", last_sign_up],
    );
    world.wait(5);
    world.forget();
    let place = format!("competition:{}", world.stored()[0].id);
    (world, place)
}

// A press on Join by member 9 with this username and this name on the server.
pub(super) fn joins(place: &str, username: &str, name: &str) -> Event {
    let Event::Press(pressed) = press(&format!("{place}:join"), 9) else {
        unreachable!();
    };
    Event::Press(Press {
        username: username.into(),
        name: name.into(),
        ..pressed
    })
}

pub(super) fn signed_up(world: &World) -> Vec<PlayerUuid> {
    world.stored()[0].sign_ups.iter().copied().collect()
}

pub(super) fn link_of_9(world: &World) -> Option<PlayerUuid> {
    let links = world.kept().links;
    let link = links.into_iter().find(|link| link.discord == id(9));
    link.map(|link| link.uuid)
}

pub(super) fn linked_card(text: &str, color: u32, undo: &str) -> Card {
    Card {
        undivided_buttons: true,
        buttons: vec![Button {
            id: format!("competition-unlink:9:{undo}"),
            label: "Unlink",
            kind: ButtonKind::Red,
            emoji: None,
            disabled: false,
        }],
        ..untitled(text, color)
    }
}

fn id_of(place: &str) -> &str {
    place.strip_prefix("competition:").unwrap()
}

// Dave joined the guild, and his profile named this account, which the server did not have then.
fn dave_joined(world: &mut World, username: &str) {
    world.members.push("Dave");
    world.handle(line("[VIP] Dave joined the guild!"));
    world.handle(fetched(Fetch::Player(DAVE), &named(Some(username))));
    world.handle(found(username, None));
    assert_eq!(world.kept().join_links.len(), 1);
}

#[test]
fn a_stored_name_links_at_the_press_without_a_read() {
    let (mut world, place) = planned("auto-join-stored");
    dave_joined(&mut world, "dave.d");
    let pressed = world.handle(joins(&place, "Dave.D", "Somebody"));
    assert_eq!(sent(&pressed), []);
    let text = "✅\u{2002}Linked you to **Dave**, because your Hypixel profile names this Discord account. **Dave** signed up for **Winter Rush**. It starts <t:1700092800:R>.";
    let undo = format!("{DAVE}:{}", id_of(&place));
    assert_eq!(*answered(&pressed), linked_card(text, GREEN, &undo));
    let facts = [
        ("Player", "Dave"),
        ("Member", "<@9>"),
        ("By", "Auto-link"),
        (
            "Reason",
            "Dave's Hypixel profile names their Discord account.",
        ),
    ];
    let seconds = unix(world.now()) - 1_700_000_000;
    let entry = log_entry("🔗", "Account linked", GREEN, Some(DAVE), &facts, seconds);
    assert!(pressed.contains(&entry), "{pressed:?}");
    let kept = world.kept();
    assert_eq!(link_of_9(&world), Some(DAVE));
    assert_eq!((kept.link_notices, kept.join_links), (vec![], vec![]));
    assert_eq!(signed_up(&world), [DAVE]);
}

#[test]
fn the_profile_of_the_one_guild_member_with_the_same_name_links() {
    for (case, username, name, discord) in [
        ("username", "bob", "Somebody", "bob"),
        ("name", "bobby.b", "BOB", "Bobby.B"),
        ("both", "bob", "Bob", "BOB"),
    ] {
        let (mut world, place) = planned(&format!("auto-join-{case}"));
        let asked = world.handle(joins(&place, username, name));
        assert_eq!(sent(&asked), [(BOBS, APPLICATION)], "{case}");
        let cause = Cause::CompetitionJoin(id(9));
        let line = super::request_causes::logged("player", APPLICATION, cause);
        assert!(asked.contains(&line), "{asked:?}");
        let read = world.handle(fetched(BOBS, &named(Some(discord))));
        let text = format!("{BOB_LINKED} {BOB_SIGNED_UP}");
        let undo = format!("{BOB}:{}", id_of(&place));
        assert_eq!(*answered(&read), linked_card(&text, GREEN, &undo), "{case}");
        assert_eq!(link_of_9(&world), Some(BOB));
        assert_eq!(world.kept().link_notices, []);
        assert_eq!(signed_up(&world), [BOB]);
    }
}

// The press gets the button, and the member no link. The actions are those of the press.
fn offers_link(world: &mut World, place: &str, username: &str, name: &str) -> Vec<Action> {
    let pressed = world.handle(joins(place, username, name));
    assert_eq!(*answered(&pressed), link_first(place));
    assert_eq!(link_of_9(world), None);
    assert_eq!(signed_up(world), []);
    pressed
}

fn turns_off(world: &mut World) {
    world.on_page("roles", "toggle:discord.auto_link", &[]);
}

type Before = fn(&mut World);

#[test]
fn a_press_that_can_link_nobody_sends_no_read() {
    let banned = |world: &mut World| {
        world.handle(slash_as("ban", &["Carl", "griefing"], &[ADMIN_ROLE]));
    };
    let on_way = |world: &mut World| {
        world.handle(link_slash(9, "t1", &["Alex"]));
    };
    let lost = |world: &mut World| {
        world.handle(DISCONNECT);
    };
    let nothing = |_: &mut World| {};
    let no_key = |world: &mut World| {
        world.settings = world.settings.clone().with_lookups(false);
        world.start_again();
        world.wait(5);
    };
    // His stored name fits and can't link, so nobody looks at Bob.
    let dave_banned = |world: &mut World| {
        dave_joined(world, "bob");
        world.handle(slash_as("ban", &["Dave", "griefing"], &[ADMIN_ROLE]));
        assert_eq!(world.kept().join_links.len(), 1);
    };
    let cases: [(&str, &str, &str, Before); 9] = [
        ("off", "bob", "Bob", turns_off),
        ("nobody", "someone", "Somebody", nothing),
        ("two-names", "bob", "Carl", nothing),
        ("no-list", "bob", "Bob", lost),
        ("linked", "steve", "Steve", nothing),
        ("banned", "carl", "Carl", banned),
        ("cooldown", "bob", "Bob", on_way),
        ("no-key", "bob", "Bob", no_key),
        ("stored", "bob", "Bob", dave_banned),
    ];
    for (case, username, name, before) in cases {
        let (mut world, place) = planned(&format!("auto-join-no-{case}"));
        before(&mut world);
        let pressed = offers_link(&mut world, &place, username, name);
        assert_eq!(sent(&pressed), [], "{case}");
        // The answer comes at once, because the press asks nobody.
        assert_eq!(answered_last(&pressed), None, "{case}");
    }
    let (mut world, place) = planned("auto-join-no-case");
    let pressed = world.handle(joins(&place, "bob", "Bob"));
    assert_eq!(sent(&pressed), [(BOBS, APPLICATION)]);
}

// Two players whose profiles name the account are a conflict. One of them has its name, too.
#[test]
fn a_stored_name_that_links_nobody_ends_the_search() {
    let (mut world, place) = planned("auto-join-conflict");
    dave_joined(&mut world, "bob");
    world.handle(line("[VIP] Bob joined the guild!"));
    world.handle(fetched(BOBS, &named(Some("bob"))));
    assert_eq!(world.kept().join_links.len(), 2);
    for _ in 0..2 {
        let pressed = offers_link(&mut world, &place, "bob", "Bob");
        assert_eq!(sent(&pressed), []);
        world.wait(10);
    }
}

#[test]
fn during_the_cooldown_of_link_a_stored_name_still_links() {
    let (mut world, place) = planned("auto-join-cooldown");
    dave_joined(&mut world, "dave.d");
    world.handle(link_slash(9, "t1", &["Alex"]));
    world.handle(joins(&place, "dave.d", "Dave"));
    assert_eq!(link_of_9(&world), Some(DAVE));
}

#[test]
fn a_read_that_does_not_name_the_member_gives_the_button() {
    let down = fetched_with_limit(BOBS, 500, "", None);
    for (case, answer) in [
        ("other", fetched(BOBS, &named(Some("somebody")))),
        ("none", fetched(BOBS, &named(None))),
        ("failed", down),
        ("limit", throttled(BOBS, 240)),
    ] {
        let (mut world, place) = planned(&format!("auto-join-read-{case}"));
        world.handle(joins(&place, "bob", "Bob"));
        let read = world.handle(answer);
        assert_eq!(*answered(&read), link_first(&place), "{case}");
        assert_eq!(link_of_9(&world), None, "{case}");
        assert_eq!(signed_up(&world), [], "{case}");
        world.wait(10);
        let again = world.handle(joins(&place, "bob", "Bob"));
        let asks_again = match case {
            "failed" => vec![(BOBS, APPLICATION)],
            // The kept answer counts, and the limit holds the request back.
            _ => vec![],
        };
        assert_eq!(sent(&again), asks_again, "{case}");
        assert_eq!(answered_last(&again).is_some(), case != "failed", "{case}");
        // The press starts the wait of /link.
        let linked = world.handle(link_slash(9, "t1", &["Alex"]));
        assert_eq!(*answered(&linked), too_soon("link"), "{case}");
    }
}

fn answered_last(actions: &[Action]) -> Option<&Card> {
    actions.iter().find_map(|action| match action {
        Action::EditResponse { card, .. } => Some(card),
        _ => None,
    })
}

// The Guild key does not know a new member at once, so the other key asks for the same player.
#[test]
fn a_press_reads_the_profile_of_one_player_also_with_both_keys() {
    let settings = leaderboards_on().with_guild_key(true);
    let (mut world, place) = planned_with("auto-join-keys", settings, "");
    let mut reads = sent(&world.handle(joins(&place, "bob", "Bob")));
    reads.extend(sent(&world.handle(refused(BOBS, OUTSIDE))));
    assert_eq!(reads, [(BOBS, GUILD), (BOBS, APPLICATION)]);
    let read = world.handle(fetched(BOBS, &named(Some("bob"))));
    assert_eq!(sent(&read), []);
    assert_eq!(link_of_9(&world), Some(BOB));
}

#[test]
fn what_changes_during_the_read_counts() {
    let admin = &[ADMIN_ROLE];
    for case in ["nothing", "off", "banned", "left", "taken"] {
        let (mut world, place) = planned(&format!("auto-join-during-{case}"));
        world.handle(joins(&place, "bob", "Bob"));
        match case {
            "nothing" => {}
            "off" => turns_off(&mut world),
            "banned" => {
                world.handle(slash_as("ban", &["Bob", "griefing"], admin));
            }
            "left" => {
                world.handle(line("[VIP] Bob left the guild!"));
            }
            _ => {
                world.handle(forcelink(3, admin, "10", "Bob"));
            }
        }
        let read = world.handle(fetched(BOBS, &named(Some("bob"))));
        if case == "nothing" {
            assert_eq!(link_of_9(&world), Some(BOB));
            continue;
        }
        assert_eq!(*answered(&read), link_first(&place), "{case}");
        assert_eq!(link_of_9(&world), None, "{case}");
        assert_eq!(signed_up(&world), [], "{case}");
    }
}

#[test]
fn a_member_who_got_another_link_during_the_read_keeps_it_and_signs_up() {
    let (mut world, place) = planned("auto-join-other-link");
    world.handle(joins(&place, "bob", "Bob"));
    world.handle(forcelink(3, &[ADMIN_ROLE], "9", "Carl"));
    let read = world.handle(fetched(BOBS, &named(Some("bob"))));
    let signed = "**Carl** signed up for **Winter Rush**. It starts <t:1700092800:R>.";
    assert_eq!(answered(&read).sections, [signed]);
    assert_eq!(answered(&read).buttons, []);
    assert_eq!(link_of_9(&world), Some(CARL));
    assert_eq!(signed_up(&world), [CARL]);
    assert!(world.kept().links.contains(&link(9, "Carl")));
}

// The member list names Bob and the profile fits, but the link can't put him in.
#[test]
fn a_competition_that_takes_no_sign_ups_links_nobody() {
    let (mut world, place) = planned_with("auto-join-closed", leaderboards_on(), "2023-11-16");
    world.go_to(november(17, 1, 0));
    let pressed = world.handle(joins(&place, "bob", "Bob"));
    let text = "You need a linked Minecraft account to sign up. Run /link first.";
    assert_eq!(*answered(&pressed), refused_card(text));
    world.go_to(november(19, 2, 0));
    let over = world.handle(joins(&place, "bob", "Bob"));
    let text = "This competition is over or was cancelled.";
    assert_eq!(*answered(&over), refused_card(text));
    assert_eq!([sent(&pressed), sent(&over)], [[], []]);
    assert_eq!(link_of_9(&world), None);
}

// Sign-ups close during the read, and the link stays.
#[test]
fn a_refusal_after_the_read_keeps_the_link_and_the_button() {
    let (mut world, place) = planned_with("auto-join-late", leaderboards_on(), "2023-11-16");
    world.go_to(november(16, 23, 59));
    world.handle(joins(&place, "bob", "Bob"));
    world.go_to(november(17, 0, 1));
    let read = world.handle(fetched(BOBS, &named(Some("bob"))));
    let text =
        format!("{BOB_LINKED} Sign-ups for Winter Rush closed at the end of 2023-11-16 UTC.");
    let card = linked_card(&text, YELLOW, BOB.as_str());
    assert_eq!(*answered(&read), card);
    assert_eq!(link_of_9(&world), Some(BOB));
}
