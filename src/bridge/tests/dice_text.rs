use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::dice_rolls::side;
use super::fun::{numbers, steve_types};
use super::fun_text::assert_safe;
use super::player_links::{link, uuid_for};
use super::*;

const MEMBERS: [&str; 4] = ["Steve", "Alex", "Bob", "Carl"];

prop_compose! {
    fn counts(uuid: PlayerUuid, dice: Dice)(
        rolls in 0..u32::MAX,
        // A dry streak or a win streak runs, never both.
        (dry, win_streak) in prop_oneof![
            (1..u32::MAX, Just(0)),
            (Just(0), 0..u32::MAX),
        ],
        longest_dry in 0..u32::MAX,
        longest_win_streak in 0..u32::MAX,
    )(
        sixes in 0..=rolls,
        sevens in 0..=rolls,
        rolls in Just(rolls),
        dry in Just(dry),
        longest_dry in Just(longest_dry),
        win_streak in Just(win_streak),
        longest_win_streak in Just(longest_win_streak),
    ) -> DiceCount {
        DiceCount {
            uuid,
            dice,
            rolls,
            sixes,
            sevens,
            dry,
            longest_dry,
            win_streak,
            longest_win_streak,
        }
    }
}

fn rows() -> impl Strategy<Value = Vec<DiceCount>> {
    let every: Vec<_> = (MEMBERS.iter())
        .flat_map(|member| Dice::ALL.map(|dice| counts(uuid_for(member), dice)))
        .collect();
    every.prop_flat_map(|rows| {
        let count = rows.len();
        prop::sample::subsequence(rows, 0..=count)
    })
}

// Mojang's names, or none, where the UUID shows.
fn names() -> impl Strategy<Value = Vec<Option<String>>> {
    prop::collection::vec(prop::option::of("[A-Za-z0-9_]{1,16}"), 3)
}

fn dice() -> impl Strategy<Value = Dice> {
    prop::sample::select(Dice::ALL.to_vec())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        ..ProptestConfig::with_failure_persistence(
            FileFailurePersistence::WithSource("proptest-regressions"),
        )
    })]

    #[test]
    fn any_counts_and_names_give_at_most_one_safe_line(
        rows in rows(),
        names in names(),
        // A Discord name keeps these two signs in the game, as its relayed lines do.
        display_name in any::<String>().prop_map(|name| name.replace(['|', '·'], "")),
        dice in dice(),
        rolled in 1..=7_u32,
        asked in 0..4_usize,
    ) {
        // Steve keeps his name, because his lines run the commands in the game.
        let mut known = vec![("Steve".to_string(), "Steve")];
        known.extend(
            names.iter().zip(&MEMBERS[1..])
                .filter_map(|(name, member)| Some((name.clone()?, *member)))
                .filter(|(name, _)| !name.eq_ignore_ascii_case("steve")),
        );
        let player_names = (known.iter())
            .map(|(name, member)| PlayerName {
                uuid: uuid_for(member),
                name: name.clone(),
                at: wall(0),
            })
            .collect();
        let asker = MEMBERS[asked];
        let kept = Kept {
            links: vec![link(9, asker)],
            player_names,
            dice_stats: rows,
            ..Kept::default()
        };
        let roll = if dice == Dice::High { "!dice high" } else { "!dice" };
        for event in [
            steve_types(roll),
            steve_types("!dice stats"),
            steve_types("!dice top"),
            discord(&display_name, roll),
            discord(&display_name, "!dice stats"),
        ] {
            let relayed = matches!(event, Event::DiscordMessage(_));
            let (kept, script) = (kept_again(&kept), side(dice, rolled));
            let (mut core, now) = ready_core_with((settings(), kept, numbers(&script)));
            let actions = core.handle(event, now);
            let sent = echoed_parts(&mut core, actions, now);
            // The relayed command goes before the answer.
            prop_assert_eq!(sent.len(), 1 + usize::from(relayed), "{:?}", sent);
            let Some(Action::SendInGame(line)) = sent.last() else {
                panic!("{sent:?}");
            };
            assert_safe(line);
            prop_assert!(!line.ends_with('…'), "{}", line);
        }
    }
}

fn kept_again(kept: &Kept) -> Kept {
    Kept {
        links: kept.links.clone(),
        player_names: kept.player_names.clone(),
        dice_stats: kept.dice_stats.clone(),
        ..Kept::default()
    }
}
