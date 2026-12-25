use super::auto_links::link;
use super::dice_rolls::{answers, count, dice_core, dice_kept, side};
use super::fun::steve_types;
use super::interaction_answers::slash_with;
use super::next_ranks::answer_card;
use super::*;

const MEMBERS: [&str; 5] = ["Steve", "Alex", "Bob", "Carl", "_Eve_"];

fn top_card(core: &mut Core, now: Instant) -> Card {
    answer_card(core.handle(slash_with(OTHER_CHANNEL, "dicetop", &[]), now))
}

fn top(members: &[&str], rows: Vec<DiceCount>) -> (String, Card) {
    let (mut core, now) = dice_core(members, dice_kept(members, rows.clone()), &[]);
    let game = answers(&mut core, steve_types("!dice top"), now);
    let (mut core, now) = dice_core(members, dice_kept(members, rows), &[]);
    (game, top_card(&mut core, now))
}

// Bob has only 9 rolls, and Dave is outside the guild. Both count in the totals.
#[test]
fn dice_top_ranks_the_members_with_ten_rolls_by_profit() {
    use Dice::{High, Normal};
    let rows = vec![
        count("Steve", Normal, 10, 0),
        count("Alex", Normal, 30, 1),
        count("Alex", High, 10, 2),
        count("Bob", Normal, 9, 9),
        count("Carl", High, 40, 1),
        count("_Eve_", Normal, 10, 0),
        DiceCount {
            sevens: 2,
            ..count("Dave", Normal, 20, 20)
        },
    ];
    let (game, card) = top(&MEMBERS, rows);
    assert_eq!(
        game,
        "The dice board starts with Alex up 128.3M coins, _Eve_ down 6.7M coins and Steve down 6.7M coins. The guild is up 364M coins."
    );
    assert_eq!(
        card.sections,
        [
            "**Dice top**\n\
             #1 Alex · up 128.3M coins\n\
             #2 \\_Eve\\_ · down 6.7M coins\n\
             #2 Steve · down 6.7M coins\n\
             #4 Carl · down 166.7M coins",
            "**Biggest donor to the Archfiend** · Carl, down 166.7M coins\n\
             **The whole guild** · up 364M coins after 129 rolls, with 33 sixes and 2 dyes",
        ]
    );
}

#[test]
fn dice_top_shows_ten_members_and_a_donor_below_them() {
    let names: Vec<String> = (1..=12).map(|number| format!("Player{number}")).collect();
    let members: Vec<&str> = names.iter().map(String::as_str).collect();
    let rows = (members.iter().zip(10..))
        .map(|(name, rolls)| count(name, Dice::Normal, rolls, 0))
        .collect();
    let (mut core, now) = dice_core(&members, dice_kept(&members, rows), &[]);
    let card = top_card(&mut core, now);
    let lines: Vec<&str> = card.sections[0].lines().collect();
    assert_eq!(lines.len(), 11, "{lines:?}");
    assert_eq!(lines[1], "#1 Player1 · down 6.7M coins");
    assert_eq!(lines[10], "#10 Player10 · down 12.7M coins");
    let donor = "**Biggest donor to the Archfiend** · Player12, down 14M coins\n";
    assert!(card.sections[1].starts_with(donor), "{card:?}");
}

#[test]
fn dice_top_names_no_donor_without_a_loss_or_a_second_member() {
    for (rows, members) in [
        (vec![count("Steve", Dice::Normal, 10, 0)], 1),
        (
            vec![
                count("Steve", Dice::Normal, 10, 1),
                count("Alex", Dice::Normal, 10, 2),
            ],
            2,
        ),
        // Nine rolls are no place, so their loss is no donor either.
        (
            vec![
                count("Steve", Dice::Normal, 10, 1),
                count("Alex", Dice::High, 9, 0),
            ],
            1,
        ),
    ] {
        let (_, card) = top(&MEMBERS, rows);
        assert_eq!(card.sections[0].lines().count(), 1 + members, "{card:?}");
        assert!(!card.sections[1].contains("donor"), "{card:?}");
    }
}

#[test]
fn dice_top_invites_members_while_nobody_has_ten_rolls() {
    for rows in [vec![], vec![count("Steve", Dice::Normal, 9, 1)]] {
        let (game, card) = top(&MEMBERS, rows);
        assert_eq!(
            game,
            "Nobody has 10 rolls yet. Roll with !dice for a place on the dice board."
        );
        let text = "Nobody has 10 rolls yet. Roll with /dice for a place on the dice board.";
        assert_eq!(card, answer("Dice top", text, GREEN));
    }
}

#[test]
fn a_player_who_leaves_is_off_the_board_until_the_rejoin_and_counts_in_the_totals() {
    let rows = vec![
        count("Steve", Dice::Normal, 10, 0),
        count("Alex", Dice::Normal, 10, 2),
    ];
    let (mut core, now) = dice_core(&MEMBERS, dice_kept(&MEMBERS, rows), &[]);
    let both = "**Dice top**\n#1 Alex · up 23.3M coins\n#2 Steve · down 6.7M coins";
    let totals = "**The whole guild** · up 16.7M coins after 20 rolls, with 2 sixes and no dyes";
    let steps = [
        (None, both),
        (
            Some("[MVP+] Alex left the guild!"),
            "**Dice top**\n#1 Steve · down 6.7M coins",
        ),
        (Some("[MVP+] Alex joined the guild!"), both),
    ];
    for (step, (notification, board)) in (0..).zip(steps) {
        let at = now + Duration::from_secs(20 * step);
        if let Some(text) = notification {
            core.handle(line(text), at);
        }
        let card = top_card(&mut core, at);
        assert_eq!(card.sections[0], board, "{notification:?}");
        assert!(card.sections[1].ends_with(totals), "{card:?}");
    }
}

// The start forgets the old names that nothing shows.
#[test]
fn the_board_keeps_the_name_of_a_player_who_rolled_long_ago() {
    let mut kept = dice_kept(&MEMBERS, vec![count("Alex", Dice::Normal, 10, 0)]);
    for name in &mut kept.player_names {
        name.at = unix_time(1_600_000_000);
    }
    let (mut core, now) = ready_core_with(kept);
    let card = top_card(&mut core, now);
    assert!(card.sections[0].contains("#1 Alex"), "{card:?}");
}

#[test]
fn a_roll_changes_the_board() {
    let kept = Kept {
        links: vec![link(9, "Steve")],
        ..dice_kept(&MEMBERS, vec![count("Steve", Dice::Normal, 9, 0)])
    };
    let (mut core, now) = dice_core(&MEMBERS, kept, &side(Dice::High, 2));
    answers(&mut core, discord("Alice", "!dice high"), now);
    assert_eq!(
        answers(
            &mut core,
            steve_types("!dice top"),
            now + Duration::from_secs(6)
        ),
        "The dice board starts with Steve down 12.7M coins. The guild is down 12.7M coins."
    );
}
