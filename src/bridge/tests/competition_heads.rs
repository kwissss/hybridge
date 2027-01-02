// The heads on the cards of a competition in the guild channel, and after a sign-up.
use super::board_heads::{BLANK, emoji, emojis_of, plain_places};
use super::competition_standings::signed_up;
use super::competition_world::{World, november};
use super::head_emojis::uploaded;
use super::*;

// Winter Rush with these members, in an app with the heads of these players.
fn with_heads(name: &str, players: &[&str], heads: &[(PlayerUuid, u64)]) -> World {
    let mut world = signed_up(name, players);
    for event in emojis_of(&[]) {
        world.handle(event);
    }
    // A head gets here as an upload, so its face is new.
    for (uuid, id) in heads {
        world.handle(uploaded(*uuid, Some(*id)));
    }
    world.go_to(november(16, 0, 5));
    world
}

fn uploads(world: &World) -> Vec<PlayerUuid> {
    let uploads = world.others.iter().filter_map(|action| match action {
        Action::UploadHeadEmoji { uuid, .. } => Some(*uuid),
        _ => None,
    });
    uploads.collect()
}

fn only_edit(world: &World) -> &Card {
    let [(_, card, true)] = &world.edits[..] else {
        panic!("{:?}", world.edits);
    };
    card
}

#[test]
fn the_live_post_gets_one_edit_when_its_missing_heads_are_there() {
    let mut world = with_heads("heads-live", &["Alex", "Bob", "Carl"], &[]);
    world.weigh(&[(ALEX, 101.0), (BOB, 103.0), (CARL, 102.0)]);
    world.forget();
    world.go_to(november(17, 0, 10));
    let small = "-# The last daily read was <t:1700179200:R>.";
    assert_eq!(
        only_edit(&world).sections[1],
        format!(
            "🥇 {BLANK} **Bob** · 3\n🥈 {BLANK} **Carl** · 2\n🥉 {BLANK} **Alex** · 1\n{small}"
        )
    );
    assert_eq!(uploads(&world), [BOB, CARL, ALEX]);
    world.forget();
    world.handle(uploaded(CARL, Some(3)));
    world.wait(5);
    // Each edit holds up the posts behind it, so the heads come together.
    assert_eq!(world.edits, []);
    // A command shows what is there.
    let asked = world.on_discord("");
    let rows = format!(
        "🥈 {} **Carl** · 2\n🥉 {BLANK} **Alex** · 1",
        emoji(CARL, 3)
    );
    assert!(asked.contains(&rows), "{asked}");
    world.handle(uploaded(ALEX, Some(1)));
    // A failed upload leaves the blank mark.
    world.handle(uploaded(BOB, None));
    world.wait(600);
    assert_eq!(
        only_edit(&world).sections[1],
        format!(
            "🥇 {BLANK} **Bob** · 3\n🥈 {} **Carl** · 2\n🥉 {} **Alex** · 1\n{small}",
            emoji(CARL, 3),
            emoji(ALEX, 1)
        )
    );
    assert_eq!(uploads(&world), []);
}

#[test]
fn a_head_that_is_ready_is_in_the_post_from_the_start() {
    let heads = [(ALEX, 1), (BOB, 2)];
    let mut world = with_heads("heads-ready", &["Alex", "Bob"], &heads);
    world.weigh(&[(ALEX, 101.0), (BOB, 103.0)]);
    world.go_to(november(16, 12, 0));
    world.forget();
    world.go_to(november(17, 0, 10));
    let card = only_edit(&world);
    let rows = format!(
        "🥇 {} **Bob** · 3\n🥈 {} **Alex** · 1\n",
        emoji(BOB, 2),
        emoji(ALEX, 1)
    );
    assert!(card.sections[1].starts_with(&rows), "{card:?}");
}

// Alex won, and the next ones stand below the podium in small text.
#[test]
fn the_result_gets_an_edit_when_its_missing_heads_come_and_none_after_it() {
    let players = ["Steve", "Alex", "Bob", "Carl"];
    let mut world = with_heads("heads-result", &players, &[]);
    world.handle(uploaded(BOB, Some(2)));
    world.weigh(&[(ALEX, 110.0), (BOB, 105.0), (CARL, 103.0), (STEVE, 101.0)]);
    world.go_to(november(18, 23, 50));
    world.forget();
    world.go_to(november(19, 0, 5));
    let result = world.posts.last().unwrap();
    // Bob's head is days old, so the bridge checks his face again.
    let bob = Event::HeadEmojiUploaded {
        uuid: BOB,
        upload: HeadUpload::Same,
    };
    let won = "## 🏆 Winter Rush\n**Alex** won with 10 Coleweight.";
    assert_eq!(
        plain_places(&result.sections[..2].join("\n")),
        format!(
            "{won}\n🥇 {BLANK} **Alex** · 10\n🥈 {} **Bob** · 5\n🥉 {BLANK} **Carl** · 3\n\
             -# #4 {BLANK} **Steve** · 1",
            emoji(BOB, 2)
        )
    );
    assert_eq!(result.head, Some(CardHead::Thumbnail(ALEX)));
    let sections = result.sections.len();

    world.forget();
    world.handle(uploaded(STEVE, Some(4)));
    world.handle(uploaded(ALEX, Some(1)));
    world.wait(5);
    assert_eq!(world.edits, []);
    world.handle(bob);
    world.handle(uploaded(CARL, None));
    world.wait(5);
    let edit = only_edit(&world);
    assert_eq!(edit.sections.len(), sections);
    assert_eq!(
        plain_places(&edit.sections[..2].join("\n")),
        format!(
            "{won}\n🥇 {} **Alex** · 10\n🥈 {} **Bob** · 5\n🥉 {BLANK} **Carl** · 3\n\
             -# #4 {} **Steve** · 1",
            emoji(ALEX, 1),
            emoji(BOB, 2),
            emoji(STEVE, 4)
        )
    );
    world.forget();
    world.go_to(november(20, 12, 0));
    assert_eq!(world.edits, []);
}

// The result is still due at a start, and goes out before Discord lists the emojis of the app.
#[test]
fn a_result_from_before_the_list_of_the_emojis_gets_its_heads() {
    let mut world = with_heads("heads-late-list", &["Alex"], &[]);
    world.weigh(&[(ALEX, 110.0)]);
    world.go_to(november(18, 23, 50));
    world.posts_work = false;
    world.go_to(november(19, 0, 5));
    world.posts_work = true;
    world.forget();
    world.start_again();
    world.wait(3);
    let won = "## 🏆 Winter Rush\n**Alex** won with 10 Coleweight.";
    let result = &world.posts.last().unwrap().sections[0];
    assert_eq!(*result, format!("{won}\n🥇 **Alex** · 10"));
    for event in emojis_of(&[]) {
        world.handle(event);
    }
    world.wait(3);
    world.forget();
    world.handle(uploaded(ALEX, Some(1)));
    world.wait(3);
    assert_eq!(
        only_edit(&world).sections[0],
        format!("{won}\n🥇 {} **Alex** · 10", emoji(ALEX, 1))
    );
}

// Discord names the post of the result only after the last head came.
#[test]
fn a_head_that_comes_before_discord_names_the_result_is_in_its_edit() {
    let mut world = with_heads("heads-early", &["Alex"], &[]);
    world.weigh(&[(ALEX, 110.0)]);
    world.go_to(november(18, 23, 50));
    world.forget();
    world.posts_held = true;
    world.go_to(november(19, 0, 5));
    assert!(world.edits.iter().all(|(_, _, enabled)| !enabled));
    world.handle(uploaded(ALEX, Some(1)));
    world.forget();
    world.name_posts();
    world.wait(1);
    assert!(
        only_edit(&world).sections[0].contains(&emoji(ALEX, 1)),
        "{:?}",
        world.edits
    );
}

#[test]
fn a_deleted_result_gets_no_edit() {
    let mut world = with_heads("heads-deleted", &["Alex"], &[]);
    world.weigh(&[(ALEX, 110.0)]);
    world.go_to(november(19, 0, 5));
    let result = NonZeroU64::new(world.last_message()).unwrap();
    world.handle(Event::MessagesDeleted(vec![result]));
    world.forget();
    world.handle(uploaded(ALEX, Some(1)));
    world.wait(5);
    assert_eq!(world.edits, []);
}

#[test]
fn the_answers_after_join_and_leave_start_with_the_head_and_have_no_title() {
    let mut world = with_heads("heads-sign-up", &[], &[(ALEX, 1)]);
    // Member 7 is Alex, and 8 is Steve, whose head is not there yet.
    let alex = format!("{}\u{2002}**Alex**", emoji(ALEX, 1));
    let ends = "It ends <t:1700352000:R>.";
    for (choice, text) in [
        (
            "join",
            format!("{alex} signed up for **Winter Rush**. {ends}"),
        ),
        (
            "join",
            format!("{alex} is already signed up for **Winter Rush**."),
        ),
        (
            "leave",
            format!("{alex} is no longer signed up for **Winter Rush**."),
        ),
        (
            "leave",
            format!("{alex} isn't signed up for **Winter Rush**."),
        ),
    ] {
        assert_eq!(world.on_discord(choice), text);
    }
    let id = world.stored()[0].id;
    assert_eq!(
        world.presses(&format!("competition:{id}:join"), 8),
        format!("**Steve** signed up for **Winter Rush**. {ends}")
    );
}

// Green is for a sign-up, and yellow for a sign-off. An answer that changes nothing is green too.
#[test]
fn the_answer_after_leave_is_yellow() {
    let mut world = with_heads("heads-colors", &[], &[]);
    let id = world.stored()[0].id;
    let mut color = |action: &str| {
        let button = format!("competition:{id}:{action}");
        let actions = world.handle(super::player_links::press(&button, 7));
        actions.into_iter().find_map(|action| match action {
            Action::Respond {
                response: Response::PrivateCard(card),
                ..
            } => card.color,
            _ => None,
        })
    };
    let (green, yellow) = (Some(GREEN), Some(YELLOW));
    let shown = ["join", "join", "leave", "leave"].map(&mut color);
    assert_eq!(shown, [green, green, yellow, green]);
}
