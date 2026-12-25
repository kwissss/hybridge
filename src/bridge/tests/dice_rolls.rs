use super::auto_links::{directory_knows, link, uuid_for};
use super::fun::{numbers, steve_types};
use super::interaction_answers::slash_with;
use super::members_page::{feed, list_of, listed};
use super::restarts::Folder;
use super::*;
use crate::store::Store;

pub(super) fn count(player: &str, dice: Dice, rolls: u32, sixes: u32) -> DiceCount {
    DiceCount {
        uuid: uuid_for(player),
        dice,
        rolls,
        sixes,
        sevens: 0,
        dry: 0,
        longest_dry: 0,
    }
}

// The numbers that make a roll of this side.
pub(super) fn side(dice: Dice, side: u32) -> Vec<(u32, u32)> {
    let (seven, six) = match dice {
        Dice::Normal => (6_666, 24),
        Dice::High => (666, 16),
    };
    match side {
        7 => vec![(seven, 0)],
        6 => vec![(seven, 1), (six, 0)],
        _ => vec![(seven, 1), (six, 1), (5, side - 1)],
    }
}

pub(super) fn dice_kept(members: &[&str], rows: Vec<DiceCount>) -> Kept {
    let mut known = members.to_vec();
    known.push("Dave");
    Kept {
        player_names: directory_knows(&known),
        dice_stats: rows,
        ..Kept::default()
    }
}

// The member list shows these members in the guild, and Dave outside it.
pub(super) fn dice_core(members: &[&str], kept: Kept, script: &[(u32, u32)]) -> (Core, Instant) {
    let (mut core, now) = ready_core_with((settings(), kept, numbers(script)));
    let names: String = members.iter().map(|name| format!("{name} ●  ")).collect();
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed(&names, &vec![false; members.len()]),
    ]);
    feed(&mut core, list, now);
    all_permissions(&mut core, now);
    let settled = guild_info_answered(&mut core, now);
    (core, settled)
}

const MEMBERS: [&str; 4] = ["Steve", "Alex", "Bob", "Zoe"];

fn saved(actions: &[Action]) -> Vec<DiceCount> {
    let rows = actions.iter().filter_map(|action| match action {
        Action::Save(Part::DiceStats(changes)) => Some(changes.written.clone()),
        _ => None,
    });
    rows.flatten().collect()
}

// The last line that an event brings into the game.
pub(super) fn answers(core: &mut Core, event: Event, now: Instant) -> String {
    let actions = core.handle(event, now);
    let sent = sends_over_time(core, actions, now);
    let Some(Action::SendInGame(line)) = sent.last() else {
        panic!("{sent:?}");
    };
    line.strip_prefix("gc ").expect(line).into()
}

#[test]
fn the_rolls_of_a_linked_member_in_the_game_and_on_discord_add_up() {
    // Discord messages of the tests come from member 9, and slash commands from member 7.
    let cases = [
        (9, discord("Alice", "!dice")),
        (7, slash_with(GUILD_CHANNEL, "dice", &[""])),
    ];
    for (member, on_discord) in cases {
        let kept = Kept {
            links: vec![link(member, "Steve")],
            ..dice_kept(&MEMBERS, vec![])
        };
        let script = [side(Dice::Normal, 6), side(Dice::Normal, 2)].concat();
        let (mut core, now) = dice_core(&MEMBERS, kept, &script);
        let first = core.handle(steve_types("!dice"), now);
        assert_eq!(saved(&first), [count("Steve", Dice::Normal, 1, 1)]);
        let second = core.handle(on_discord, now + Duration::from_secs(5));
        let both = DiceCount {
            dry: 1,
            longest_dry: 1,
            ..count("Steve", Dice::Normal, 2, 1)
        };
        assert_eq!(saved(&second), [both]);
    }
}

#[test]
fn a_roll_without_a_link_and_a_hint_store_nothing() {
    let kept = dice_kept(&MEMBERS, vec![]);
    let (mut core, now) = dice_core(&MEMBERS, kept, &side(Dice::Normal, 6));
    let actions = core.handle(discord("Alice", "!dice"), now);
    assert_eq!(saved(&actions), []);
    let sent = sends_over_time(&mut core, actions, now);
    let rolled = "Alice rolled a 6 on the Archfiend Dice and won 15M coins!";
    assert_eq!(sent, [gc("Alice: !dice"), gc(rolled)]);

    let kept = dice_kept(&MEMBERS, vec![]);
    let (mut core, now) = dice_core(&MEMBERS, kept, &side(Dice::Normal, 1));
    let hint = core.handle(steve_types("!dice low"), now);
    assert_eq!(saved(&hint), []);
    let roll = core.handle(steve_types("!dice"), now + Duration::from_secs(10));
    assert_eq!(saved(&roll).len(), 1);
}

#[test]
fn the_dry_streaks_are_right_after_a_6_a_7_and_a_restart() {
    let folder = Folder::new("dice");
    let database = folder.0.join("hybridge.db");
    // The side of each roll, then the current and the longest dry streak after it.
    let rolls = [
        (1, 1, 1),
        (5, 2, 2),
        (6, 0, 2),
        (3, 1, 2),
        (7, 0, 2),
        (4, 1, 2),
        (2, 2, 2),
        (1, 3, 3),
    ];
    for (side_rolled, dry, longest_dry) in rolls {
        // Each roll comes after a restart.
        let store = Store::open(&database).unwrap();
        let kept = Kept {
            player_names: directory_knows(&["Steve"]),
            ..store.kept(wall(0)).unwrap()
        };
        let (mut core, now) =
            settled_core_with((settings(), kept, numbers(&side(Dice::High, side_rolled))));
        for action in core.handle(steve_types("!dice high"), now) {
            if let Action::Save(part) = action {
                store.save(&part, wall(0)).unwrap();
            }
        }
        let [row] = &store.kept(wall(0)).unwrap().dice_stats[..] else {
            panic!("one row");
        };
        assert_eq!((row.dry, row.longest_dry), (dry, longest_dry), "{row:?}");
    }
    let rows = Store::open(&database).unwrap().kept(wall(0)).unwrap();
    let expected = DiceCount {
        sevens: 1,
        dry: 3,
        longest_dry: 3,
        ..count("Steve", Dice::High, 8, 1)
    };
    assert_eq!(rows.dice_stats, [expected]);
}

#[test]
fn a_6_or_a_7_names_a_dry_streak_above_the_usual_one() {
    let normal = "the Archfiend Dice and won";
    let high = "the High Class Archfiend Dice and won";
    for (dice, command, dry, rolled, line) in [
        (
            Dice::Normal,
            "!dice",
            24,
            6,
            format!("6 on {normal} 15M coins!"),
        ),
        (
            Dice::Normal,
            "!dice",
            25,
            6,
            format!("6 on {normal} 15M coins, after 25 rolls without one!"),
        ),
        (
            Dice::Normal,
            "!dice",
            1_025,
            7,
            format!("7 on {normal} an Archfiend Dye, after 1,025 rolls without one!"),
        ),
        (
            Dice::High,
            "!dice high",
            16,
            6,
            format!("6 on {high} 100M coins!"),
        ),
        (
            Dice::High,
            "!dice high",
            17,
            6,
            format!("6 on {high} 100M coins, after 17 rolls without one!"),
        ),
        (
            Dice::High,
            "!dice high",
            17,
            7,
            format!("7 on {high} an Archfiend Dye, after 17 rolls without one!"),
        ),
        (
            Dice::Normal,
            "!dice",
            30,
            5,
            "5 on the Archfiend Dice, +80 health.".into(),
        ),
    ] {
        // Alex leads by far, so no 6 takes the lead.
        let rows = vec![
            DiceCount {
                dry,
                longest_dry: dry,
                ..count("Steve", dice, dry, 0)
            },
            count("Alex", Dice::High, 100, 100),
        ];
        let kept = dice_kept(&MEMBERS, rows);
        let (mut core, now) = dice_core(&MEMBERS, kept, &side(dice, rolled));
        assert_eq!(
            answers(&mut core, steve_types(command), now),
            format!("Steve rolled a {line}"),
            "{dry}"
        );
    }
}

#[test]
fn only_a_6_that_puts_a_player_alone_in_first_place_announces_the_lead() {
    use Dice::{High, Normal};
    let leads = "6 on the Archfiend Dice and won 15M coins, and now leads the dice board!";
    let plain = "6 on the Archfiend Dice and won 15M coins!";
    let loss = "3 on the Archfiend Dice, -40 health.";
    let dry = |rolls| DiceCount {
        dry: rolls,
        longest_dry: rolls,
        ..count("Steve", Normal, rolls, 0)
    };
    for (name, rows, rolled, line) in [
        (
            "from the second place",
            vec![count("Steve", Normal, 30, 0), count("Alex", Normal, 20, 0)],
            6,
            leads,
        ),
        (
            "from a shared first place with a later name",
            vec![count("Steve", Normal, 20, 0), count("Zoe", Normal, 20, 0)],
            6,
            leads,
        ),
        (
            "from a shared first place",
            vec![count("Steve", Normal, 20, 0), count("Alex", Normal, 20, 0)],
            6,
            leads,
        ),
        (
            "alone in first place already",
            vec![count("Steve", Normal, 20, 1), count("Alex", Normal, 20, 0)],
            6,
            plain,
        ),
        (
            "to a shared first place with a later name",
            vec![count("Steve", Normal, 19, 0), count("Zoe", Normal, 20, 1)],
            6,
            plain,
        ),
        (
            "to a shared first place",
            vec![count("Steve", Normal, 19, 0), count("Alex", Normal, 20, 1)],
            6,
            plain,
        ),
        (
            "not enough",
            vec![count("Steve", Normal, 20, 0), count("Alex", High, 20, 2)],
            6,
            plain,
        ),
        (
            "after a long dry streak",
            vec![dry(30), count("Alex", Normal, 20, 0)],
            6,
            leads,
        ),
        (
            "with the ninth roll",
            vec![count("Steve", Normal, 8, 0), count("Alex", Normal, 20, 0)],
            6,
            plain,
        ),
        (
            "with the tenth roll",
            vec![count("Steve", Normal, 9, 0)],
            6,
            leads,
        ),
        (
            "with a tenth roll that loses coins",
            vec![count("Steve", Normal, 9, 0), count("Alex", Normal, 40, 0)],
            3,
            loss,
        ),
        (
            "below a player outside the guild",
            vec![
                count("Steve", Normal, 30, 0),
                count("Alex", Normal, 20, 0),
                count("Dave", High, 20, 20),
            ],
            6,
            plain,
        ),
    ] {
        let kept = dice_kept(&MEMBERS, rows);
        let (mut core, now) = dice_core(&MEMBERS, kept, &side(Normal, rolled));
        assert_eq!(
            answers(&mut core, steve_types("!dice"), now),
            format!("Steve rolled a {line}"),
            "{name}"
        );
    }
}

#[test]
fn a_player_outside_the_guild_can_take_the_lead() {
    let kept = Kept {
        links: vec![link(9, "Dave")],
        ..dice_kept(
            &MEMBERS,
            vec![
                count("Dave", Dice::Normal, 20, 0),
                count("Alex", Dice::Normal, 20, 0),
            ],
        )
    };
    let (mut core, now) = dice_core(&MEMBERS, kept, &side(Dice::Normal, 6));
    assert_eq!(
        answers(&mut core, discord("Dave", "!dice"), now),
        "Dave rolled a 6 on the Archfiend Dice and won 15M coins, and now leads the dice board!"
    );
}
