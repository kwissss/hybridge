// The parts of the card of a planned and of a running competition.
use super::competition_standings::signed_up;
use super::competition_world::november;
use super::*;

const QUESTION: &str = "## 🏆 Winter Rush\nWho gains the most Coleweight?";
const NOTE: &str =
    "-# You need a linked Minecraft account. Run /link first, or type `!comp join` in guild chat.";
const COUNTS: [(&[&str], &str); 3] = [
    (&[], "Nobody has signed up yet."),
    (&["Alex"], "**1** member has signed up."),
    (&["Alex", "Bob", "Carl"], "**3** members have signed up."),
];

#[test]
fn a_planned_competition_shows_its_dates_as_facts_and_its_count() {
    for (players, count) in COUNTS {
        let mut world = signed_up("cards-planned", players);
        // The start of the bridge draws the card again.
        world.start_again();
        world.wait(5);
        let (_, card, true) = world.edits.last().unwrap() else {
            panic!("{:?}", world.edits);
        };
        assert_eq!(
            card.sections,
            [
                QUESTION,
                "**Starts** · <t:1700092800:F>, <t:1700092800:R>\n\
                 **Ends** · <t:1700352000:F>",
                count,
                NOTE,
            ]
        );
        let red: Vec<(&str, bool)> = (card.buttons.iter())
            .map(|button| (button.label, button.kind == ButtonKind::Red))
            .collect();
        assert_eq!(red, [("Join", false), ("Leave", true)]);
    }
}

#[test]
fn a_running_competition_shows_the_first_three_only_after_a_gain() {
    let dates = "**Started** · <t:1700092800:F>\n\
                 **Ends** · <t:1700352000:F>, <t:1700352000:R>";
    for (players, count) in COUNTS {
        let mut world = signed_up("cards-running", players);
        world.go_to(november(16, 0, 5));
        let card = world.posts.last().unwrap();
        assert_eq!(card.sections, [QUESTION, dates, count, NOTE]);
        world.weigh(&[(ALEX, 101.5)]);
        world.forget();
        world.go_to(november(17, 0, 10));
        if players.is_empty() {
            assert_eq!(world.edits, []);
            continue;
        }
        let (_, card, _) = world.edits.last().unwrap();
        let podium = "🥇 **Alex** · 1.5\n-# The last daily read was <t:1700179200:R>.";
        assert_eq!(card.sections, [QUESTION, podium, dates, count, NOTE]);
    }
}
