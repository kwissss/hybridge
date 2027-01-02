use super::competition_standings::signed_up;
use super::competition_world::{World, november};
use super::panel::{PANEL, member_press, panel_press};
use super::*;

const DAY: u64 = 86_400;

fn result(world: &World) -> bool {
    let mut lines = world.lines.iter();
    lines.any(|line| line.starts_with("Winter Rush is over."))
}

#[test]
fn a_result_stays_for_365_days() {
    let mut world = signed_up("upkeep-year", &["Alex"]);
    world.go_to(november(19, 0, 5));
    assert!(result(&world));
    let gone = november(19, 0, 0) + Duration::from_secs(365 * DAY);
    world.down_until(gone - Duration::from_secs(60));
    world.wait(30);
    assert_eq!(world.stored().len(), 1);
    world.wait(40);
    assert_eq!(world.stored(), []);
    let none = "There is no competition yet. An admin can plan one with /config.";
    assert_eq!(world.in_game("Bob", "!comp"), none);
}

#[test]
fn a_deleted_card_gets_no_edits_and_the_next_stage_posts_its_own() {
    let mut world = signed_up("upkeep-deleted", &["Alex"]);
    let card = NonZeroU64::new(101).unwrap();
    world.handle(Event::MessagesDeleted(vec![card]));
    assert_eq!(world.stored()[0].card, None);
    world.in_game("Bob", "!comp join");
    world.go_to(november(15, 23, 0));
    assert_eq!((&world.edits[..], &world.posts[..]), (&[][..], &[][..]));
    world.go_to(november(16, 0, 1));
    assert_eq!(world.posts.len(), 1);
    assert_eq!(world.edits, []);
}

#[test]
fn a_move_to_another_server_closes_the_card_and_posts_it_there() {
    let mut world = signed_up("upkeep-move", &["Alex"]);
    world.open("bridge_topic");
    world.handle(panel_press("confirm_move:server", &[], "b1"));
    let [(101, card, false)] = &world.edits[..] else {
        panic!("{:?}", world.edits);
    };
    assert_eq!(
        card.sections,
        ["## 🏆 Winter Rush\nThis competition moved to another Discord server."]
    );
    world.wait(60);
    assert_eq!(world.posts, []);
    // The admin roles left with the old server.
    world.handle(member_press("open:channels", &[], &[], true, "t1"));
    let set = format!("cfg:{PANEL}:set:discord.guild_channel");
    world.handle(member_press(&set, &["42"], &[], true, "b1"));
    world.wait(5);
    let [card] = &world.posts[..] else {
        panic!("{:?}", world.posts);
    };
    assert_eq!(card.sections[2], "**1** member has signed up.");
    assert_eq!(world.stored()[0].card.unwrap().message.get(), 102);
}

#[test]
fn the_names_of_the_competitors_stay() {
    let old = wall(0) - Duration::from_secs(100 * DAY);
    let named = |uuid: PlayerUuid| PlayerName {
        uuid,
        name: "Somebody".into(),
        at: old,
    };
    let competition = |id: u64, stage: Stage| Competition {
        id,
        name: "Winter Rush".into(),
        first: november(16, 0, 0),
        last: november(18, 0, 0),
        sign_up_until: None,
        first_set: november(14, 0, 0),
        stage,
        sign_ups: [ALEX].into(),
        removed_players: [DAVE].into(),
        card: None,
        post_due: false,
        line_due: None,
        standings: vec![(BOB, 5.0)],
        unread: 0,
    };
    let kept = Kept {
        competitions: vec![competition(1, Stage::Ended)],
        player_names: vec![named(ALEX), named(BOB), named(CARL), named(DAVE)],
        ..Kept::default()
    };
    let mut core = core_from((settings(), kept));
    let started = core.handle(Event::Tick, Instant::now());
    let removed = started.iter().find_map(|action| match action {
        Action::Save(Part::PlayerNames(changes)) => Some(&changes.removed[..]),
        _ => None,
    });
    assert_eq!(removed, Some(&[CARL][..]));
}
