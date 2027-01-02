use super::board_heads::plain_places;
use super::coleweight_top::guild_of_13;
use super::competition_standings::signed_up;
use super::competition_world::{Shows, november};
use super::player_links::{directory_knows, link, press, uuid_for};
use super::*;

const READER: u64 = 7;

// The result of a competition with this many members. The first one, Player001, gained the most,
// and each one after it gained 1 less. The reader is linked to Player034.
pub(super) fn ended_with(members: usize) -> (Core, Instant) {
    let names: Vec<String> = (1..=members).map(|n| format!("Player{n:03}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let gains = names.iter().zip(0..).map(|(name, behind): (_, u32)| {
        let gain = 200.0 - f64::from(behind);
        (uuid_for(name), gain)
    });
    let first = wall(0) - Duration::from_secs(3 * 86_400);
    let result = Competition {
        id: 1,
        name: "Winter Rush".into(),
        first,
        last: first + Duration::from_secs(86_400),
        sign_up_until: None,
        first_set: first,
        stage: Stage::Ended,
        sign_ups: names.iter().map(|name| uuid_for(name)).collect(),
        removed_players: [].into(),
        card: None,
        post_due: false,
        line_due: None,
        standings: gains.collect(),
        unread: 0,
    };
    settled_core_with((
        super::coleweight_rounds::leaderboards_on(),
        Kept {
            competitions: vec![result],
            player_names: directory_knows(&names),
            links: vec![link(READER, "Player034")],
            ..Kept::default()
        },
    ))
}

pub(super) fn result_of(core: &mut Core, now: Instant) -> Card {
    match core.handle(slash("competition", 9, "t1"), now).remove(0) {
        Action::Respond {
            response: Response::Card(card),
            ..
        } => card,
        other => panic!("{other:?}"),
    }
}

// The private card of a press, or the card that replaces it.
pub(super) fn pressed(core: &mut Core, button: &str, member: u64, now: Instant) -> Card {
    let turned = button.ends_with("prev") || button.ends_with("next");
    let mut actions = core.handle(press(button, member), now);
    actions.retain(|action| !matches!(action, Action::UploadHeadEmoji { .. }));
    match actions.remove(0) {
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        } if !turned => card,
        Action::Respond {
            response: Response::UpdateCard(card),
            ..
        } if turned => card,
        other => panic!("{other:?}"),
    }
}

fn button(card: &Card, label: &str) -> String {
    let button = card.buttons.iter().find(|button| button.label == label);
    button.expect(label).id.clone()
}

fn rows(card: &Card) -> Vec<String> {
    let rows = card.sections[1].lines();
    rows.map(plain_places).collect()
}

#[test]
fn a_result_shows_the_podium_beside_the_winners_head_and_the_next_seven_in_small_text() {
    let (mut core, now) = ended_with(45);
    let card = result_of(&mut core, now);
    let sections: Vec<String> = card.sections.iter().map(|one| plain_places(one)).collect();
    assert_eq!(
        sections,
        [
            "## 🏆 Winter Rush\n**Player001** won with 200 Coleweight.\n\
             🥇 **Player001** · 200\n🥈 **Player002** · 199\n🥉 **Player003** · 198",
            "-# #4 **Player004** · 197\n-# #5 **Player005** · 196\n-# #6 **Player006** · 195\n\
             -# #7 **Player007** · 194\n-# #8 **Player008** · 193\n-# #9 **Player009** · 192\n\
             -# #10 **Player010** · 191",
            "-# 2023-11-11 to 2023-11-12 UTC. 45 members took part and gained 8,010 together.",
        ]
    );
    assert_eq!(card.head, Some(CardHead::Thumbnail(uuid_for("Player001"))));
    let labels: Vec<&str> = card.buttons.iter().map(|button| button.label).collect();
    assert_eq!(labels, ["Full standings"]);
}

#[test]
fn a_result_that_shows_everyone_has_no_button_for_the_full_standings() {
    for (members, buttons) in [(3, 0), (10, 0), (11, 1)] {
        let (mut core, now) = ended_with(members);
        let card = result_of(&mut core, now);
        assert_eq!(card.buttons.len(), buttons, "{members}");
        assert!(card.sections.iter().all(|section| !section.is_empty()));
    }
}

#[test]
fn the_full_standings_open_on_the_page_of_the_reader() {
    let (mut core, now) = ended_with(45);
    let full = button(&result_of(&mut core, now), "Full standings");
    let card = pressed(&mut core, &full, READER, now);
    assert_eq!(
        card.sections[0],
        "## 🏆 Winter Rush\nYou are **#34** with 167 Coleweight."
    );
    let shown = rows(&card);
    assert_eq!(shown.len(), 20);
    assert_eq!(shown[0], "#21 **Player021** · 180");
    assert_eq!(shown[13], "#34 **Player034** · 167 ← you");
    assert_eq!(shown[19], "#40 **Player040** · 161");
    assert_eq!(card.sections[2], "-# Page 2 of 3");
}

#[test]
fn a_reader_without_a_link_or_a_place_starts_at_the_first_page() {
    let (mut core, now) = ended_with(45);
    let full = button(&result_of(&mut core, now), "Full standings");
    let card = pressed(&mut core, &full, 8, now);
    assert_eq!(card.sections[0], "## 🏆 Winter Rush");
    assert_eq!(rows(&card)[0], "🥇 **Player001** · 200");
    // Player034 is linked and did not take part.
    let (mut core, now) = ended_with(33);
    let card = pressed(&mut core, &full, READER, now);
    assert_eq!(card.sections[0], "## 🏆 Winter Rush");
    assert_eq!(card.sections[2], "-# Page 1 of 2");
}

#[test]
fn previous_and_next_turn_the_page_and_stop_at_the_ends() {
    let (mut core, now) = ended_with(45);
    let full = button(&result_of(&mut core, now), "Full standings");
    let card = pressed(&mut core, &full, READER, now);
    let (previous, next) = (button(&card, "Previous"), button(&card, "Next"));
    let greyed = |card: &Card| -> Vec<bool> {
        let buttons = card.buttons.iter();
        buttons.map(|button| button.disabled).collect()
    };
    assert_eq!(greyed(&card), [false, false]);
    // A second quick press of Next comes with the same ID and stays on the last page.
    for _ in 0..2 {
        let last = pressed(&mut core, &next, READER, now);
        assert_eq!(last.sections[2], "-# Page 3 of 3");
        assert_eq!(rows(&last).len(), 5);
        assert_eq!(greyed(&last), [false, true]);
        assert_eq!(button(&last, "Next"), next);
    }
    pressed(&mut core, &previous, READER, now);
    let first = pressed(&mut core, &previous, READER, now);
    assert_eq!(first.sections[2], "-# Page 1 of 3");
    assert_eq!(greyed(&first), [true, false]);
}

#[test]
fn a_page_that_the_bridge_forgot_turns_from_the_page_of_the_reader() {
    let (mut core, now) = ended_with(45);
    let full = button(&result_of(&mut core, now), "Full standings");
    let next = button(&pressed(&mut core, &full, READER, now), "Next");
    let (mut core, now) = ended_with(45);
    let card = pressed(&mut core, &next, READER, now);
    assert_eq!(card.sections[2], "-# Page 3 of 3");
}

#[test]
fn a_result_that_is_gone_says_so() {
    let (mut core, now) = ended_with(11);
    let card = pressed(&mut core, "standings:2", READER, now);
    assert_eq!(
        card.sections,
        [
            "**Competition**\nThis competition was cancelled, or its result is over a year old. /competition shows the latest one."
        ]
    );
}

#[test]
fn a_shared_first_place_shows_no_head() {
    let mut world = signed_up("full-standings-shared", &["Alex", "Bob", "Carl"]);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 105.0), (BOB, 105.0), (CARL, 101.0)]);
    world.go_to(november(19, 0, 5));
    let card = world.posts.last().unwrap();
    assert_eq!(card.head, None);
    assert!(card.sections[0].ends_with(
        "**Alex and Bob** won with 5 Coleweight.\n\
         🥇 **Alex** · 5\n🥇 **Bob** · 5\n🥉 **Carl** · 1"
    ));
}

// The full standings of a running competition say how old they are, and one that everybody left
// still answers.
#[test]
fn a_running_competition_shows_its_full_standings_too() {
    let mut world = signed_up("full-standings-running", &["Alex", "Bob"]);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 101.0), (BOB, 103.0)]);
    world.go_to(november(17, 0, 10));
    let id = world.stored()[0].id;
    let button = format!("standings:{id}");
    // The member with ID 7 is Alex.
    assert_eq!(
        world.presses(&button, 7),
        "## 🏆 Winter Rush\nYou are **#2** with 1 Coleweight.\n\
         🥇 **Bob** · 3\n🥈 **Alex** · 1 ← you\n-# The last daily read was <t:1700179200:R>."
    );
    world.in_game("Alex", "!comp leave");
    world.in_game("Bob", "!comp leave");
    assert_eq!(
        world.presses(&button, 7),
        "**Competition**\nNobody is signed up for Winter Rush."
    );
}

#[test]
fn a_running_competition_with_more_than_ten_members_has_the_button_once_somebody_gains() {
    // The day of wall(0), which is 2023-11-14 at 22:13:20 UTC.
    let first = wall(0) - Duration::from_secs(22 * 3_600 + 13 * 60 + 20);
    let card = |gained: f64| {
        let (mut core, now) = guild_of_13(|members, kept| {
            kept.competitions = vec![Competition {
                id: 1,
                name: "Winter Rush".into(),
                first,
                last: first,
                sign_up_until: None,
                first_set: first - Duration::from_secs(3_600),
                stage: Stage::Running,
                sign_ups: members.iter().copied().collect(),
                removed_players: [].into(),
                card: None,
                post_due: false,
                line_due: None,
                standings: vec![],
                unread: 0,
            }];
            let gains = members
                .iter()
                .zip(1_u32..)
                .map(|(uuid, times)| ColeweightGain {
                    uuid: *uuid,
                    at: wall(0),
                    since: Some(first),
                    gain: gained * f64::from(times),
                });
            kept.coleweight.gains = gains.collect();
        });
        result_of(&mut core, now)
    };
    let some = card(2.0);
    assert!(
        some.sections[1].ends_with("\n#10 **player\\_04** · 8\nand 3 more."),
        "{:?}",
        some.sections
    );
    assert_eq!(button(&some, "Full standings"), "standings:1");
    let none = card(0.0);
    assert_eq!(
        none.sections[1],
        "Nobody who signed up has gained Coleweight yet."
    );
    assert_eq!(none.buttons, []);
}

// The last day is over, and Bob's last read is still missing.
#[test]
fn between_the_end_and_the_result_the_button_shows_no_old_standings() {
    let mut world = signed_up("full-standings-end", &["Alex", "Bob"]);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 101.0), (BOB, 103.0)]);
    world.go_to(november(18, 12, 0));
    let id = world.stored()[0].id;
    world.shows.insert(BOB, Shows::Nothing);
    world.go_to(november(19, 0, 30));
    let over = "## 🏆 Winter Rush\nIt is over. The result comes within an hour.";
    assert_eq!(world.presses(&format!("standings:{id}"), 7), over);
    assert_eq!(world.presses(&format!("standings:{id}:9:next"), 7), over);
    world.go_to(november(19, 1, 0));
    let result = world.presses(&format!("standings:{id}"), 7);
    assert!(
        result.contains("You are **#2** with 1 Coleweight."),
        "{result}"
    );
}

#[test]
fn a_member_without_a_gain_stands_below_the_podium() {
    let mut world = signed_up("full-standings-podium", &["Alex", "Bob"]);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 101.0)]);
    world.go_to(november(19, 0, 5));
    assert_eq!(
        world.posts.last().unwrap().sections[..2],
        [
            "## 🏆 Winter Rush\n**Alex** won with 1 Coleweight.\n🥇 **Alex** · 1",
            "-# #2 **Bob** · 0"
        ]
    );
}

#[test]
fn each_private_card_keeps_its_own_page_for_a_day() {
    let (mut core, now) = ended_with(45);
    let mut presses = |button: &str, card: u64, later: u64| {
        let Event::Press(mut press) = press(button, 8) else {
            unreachable!()
        };
        press.interaction.id = NonZeroU64::new(card).unwrap();
        let actions = core.handle(Event::Press(press), now + Duration::from_secs(later));
        let card = actions.into_iter().find_map(|action| match action {
            Action::Respond {
                response: Response::PrivateCard(card) | Response::UpdateCard(card),
                ..
            } => Some(card),
            _ => None,
        });
        card.unwrap().sections[2].clone()
    };
    assert_eq!(presses("standings:1", 21, 0), "-# Page 1 of 3");
    assert_eq!(presses("standings:1:21:next", 31, 1), "-# Page 2 of 3");
    assert_eq!(presses("standings:1", 22, 2), "-# Page 1 of 3");
    assert_eq!(presses("standings:1:22:next", 32, 3), "-# Page 2 of 3");
    // Each press drops the pages that are too old.
    let hour = 3_600;
    assert_eq!(presses("standings:1", 23, 19 * hour), "-# Page 1 of 3");
    let turned = presses("standings:1:21:next", 33, 20 * hour);
    assert_eq!(turned, "-# Page 3 of 3");
}
