use super::board_heads::plain_places;
use super::dice_rolls::{answers, count, dice_core, dice_kept, side};
use super::fun::steve_types;
use super::interaction_answers::slash_with;
use super::next_ranks::answer_card;
use super::player_links::link;
use super::*;

const MEMBERS: [&str; 5] = ["Steve", "Alex", "Bob", "Carl", "_Eve_"];

fn top_card(core: &mut Core, now: Instant) -> Card {
    answer_card(core.handle(slash_with(OTHER_CHANNEL, "dicetop", &[]), now))
}

fn plain_sections(card: &Card) -> Vec<String> {
    card.sections.iter().map(|one| plain_places(one)).collect()
}

fn top(members: &[&str], rows: Vec<DiceCount>) -> (String, Card) {
    let (mut core, now) = dice_core(members, dice_kept(members, rows.clone()), &[]);
    let game = answers(&mut core, steve_types("!dice top"), now);
    let (mut core, now) = dice_core(members, dice_kept(members, rows), &[]);
    (game, top_card(&mut core, now))
}

// Bob has only 9 rolls, so he counts only in the totals. Dave is outside the guild.
#[test]
fn dice_top_ranks_the_players_with_ten_rolls_by_profit() {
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
        "Top dice profit, #1 Dave up 286.7M, #2 Alex up 128.3M, #3 _Eve_ down 6.7M, #3 Steve down 6.7M, #5 Carl down 166.7M, everyone up 364M"
    );
    assert_eq!(
        plain_sections(&card),
        [
            "### Dice top",
            "#1 **Dave** · up 286.7M coins\n\
             #2 **Alex** · up 128.3M coins\n\
             #3 **\\_Eve\\_** · down 6.7M coins\n\
             #3 **Steve** · down 6.7M coins\n\
             #5 **Carl** · down 166.7M coins",
            "**Biggest donor to the Archfiend** · Carl\n\
             **Everyone together** · up 364M coins",
            "-# 129 rolls, 33 sixes, 2 dyes",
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
    let sections = plain_sections(&card);
    let lines: Vec<&str> = sections[1].lines().collect();
    assert_eq!(lines.len(), 10, "{lines:?}");
    assert_eq!(lines[0], "#1 **Player1** · down 6.7M coins");
    assert_eq!(lines[9], "#10 **Player10** · down 12.7M coins");
    let donor = "**Biggest donor to the Archfiend** · Player12\n";
    assert!(sections[2].starts_with(donor), "{card:?}");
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
        assert_eq!(card.sections[1].lines().count(), members, "{card:?}");
        let facts = &card.sections[2];
        assert!(facts.starts_with("**Everyone together** · "), "{card:?}");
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
fn a_player_who_leaves_keeps_their_place() {
    let rows = vec![
        count("Steve", Dice::Normal, 10, 0),
        count("Alex", Dice::Normal, 10, 2),
    ];
    let (mut core, now) = dice_core(&MEMBERS, dice_kept(&MEMBERS, rows), &[]);
    core.handle(line("[MVP+] Alex left the guild!"), now);
    let card = top_card(&mut core, now);
    assert_eq!(
        plain_sections(&card)[1],
        "#1 **Alex** · up 23.3M coins\n#2 **Steve** · down 6.7M coins"
    );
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
    assert!(card.sections[1].contains("#1 **Alex**"), "{card:?}");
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
        "Top dice profit, #1 Steve down 12.7M, everyone down 12.7M"
    );
}
