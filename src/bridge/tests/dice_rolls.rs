use super::fun::{numbers, steve_types};
use super::interaction_answers::slash_with;
use super::members_page::{feed, list_of, listed};
use super::player_links::{directory_knows, link, uuid_for};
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
        win_streak: 0,
        longest_win_streak: 0,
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
        let one = DiceCount {
            win_streak: 1,
            longest_win_streak: 1,
            ..count("Steve", Dice::Normal, 1, 1)
        };
        assert_eq!(saved(&first), [one]);
        let second = core.handle(on_discord, now + Duration::from_secs(5));
        let both = DiceCount {
            dry: 1,
            longest_dry: 1,
            longest_win_streak: 1,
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
fn roll_as_a_kind_rolls_the_high_class_dice_and_counts_there() {
    let rolled = "rolled a 6 on the High Class Archfiend Dice and won 100M coins, \
                  on their first roll ever!";
    let on_discord = |text: &str| discord("Alice", text);
    for (name, types, roll) in [
        ("Steve", steve_types as fn(&str) -> Event, "!dice roll"),
        ("Steve", steve_types, "!roll roll"),
        ("Steve", steve_types, "!Dice ROLL!"),
        ("Alice", on_discord, "!dice roll"),
        ("Alice", on_discord, "!roll roll"),
    ] {
        let kept = Kept {
            links: vec![link(9, "Steve")],
            ..dice_kept(&MEMBERS, vec![])
        };
        let (mut core, now) = dice_core(&MEMBERS, kept, &side(Dice::High, 6));
        let line = answers(&mut core, types(roll), now);
        assert_eq!(line, format!("{name} {rolled}"), "{roll}");
        // The prize of 100M minus the cost of 6,666,666.
        let stats = "Steve up 93.3M coins, 1 roll, 1 six, no dyes, 9 more rolls for a place";
        let later = now + Duration::from_secs(10);
        assert_eq!(
            answers(&mut core, types("!dice stats"), later),
            stats,
            "{roll}"
        );
    }
}

#[test]
fn the_other_words_after_dice_keep_their_meaning() {
    let rolled = "Steve rolled a 6 on the Archfiend Dice and won 15M coins, \
                  after 10 rolls without one!";
    // Ten rolls cost 6,666,660.
    let stats = "Steve down 6.7M coins, 10 rolls, no sixes, no dyes, place 1 of 1";
    let top = "Top dice profit, #1 Steve down 6.7M, everyone down 6.7M";
    let hint = "Steve, roll with !dice or !dice high, or see !dice stats and !dice top.";
    for (text, expected) in [
        ("!dice", rolled),
        ("!roll", rolled),
        ("!dice stats", stats),
        ("!dice top", top),
        ("!dice banana", hint),
    ] {
        let row = DiceCount {
            dry: 10,
            longest_dry: 10,
            ..count("Steve", Dice::Normal, 10, 0)
        };
        let kept = dice_kept(&MEMBERS, vec![row]);
        let (mut core, now) = dice_core(&MEMBERS, kept, &side(Dice::Normal, 6));
        assert_eq!(
            answers(&mut core, steve_types(text), now),
            expected,
            "{text}"
        );
    }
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
        longest_win_streak: 1,
        ..count("Steve", Dice::High, 8, 1)
    };
    assert_eq!(rows.dice_stats, [expected]);
}

#[test]
fn a_6_names_its_dry_streak_and_a_7_its_dye_and_rolls() {
    let normal = "the Archfiend Dice and won";
    let high = "the High Class Archfiend Dice and won";
    for (dice, command, dry, rolled, line) in [
        (
            Dice::Normal,
            "!dice",
            24,
            6,
            format!("6 on {normal} 15M coins, after 24 rolls without one!"),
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
            format!("7 on {normal} their first Archfiend Dye after 1,026 rolls!"),
        ),
        (
            Dice::High,
            "!dice high",
            16,
            6,
            format!("6 on {high} 100M coins, after 16 rolls without one!"),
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
            format!("7 on {high} their first Archfiend Dye after 18 rolls!"),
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

// The row that rolls without a win, then wins in a row, and then a dry streak make.
fn played(player: &str, dice: Dice, [before, wins, dry]: [u32; 3]) -> DiceCount {
    DiceCount {
        dry,
        longest_dry: dry.max(before),
        win_streak: if dry == 0 { wins } else { 0 },
        longest_win_streak: wins,
        ..count(player, dice, before + wins + dry, wins)
    }
}

#[test]
fn only_a_6_that_puts_a_player_alone_in_first_place_announces_the_lead() {
    use Dice::{High, Normal};
    let plain = |dry: u32| {
        format!("6 on the Archfiend Dice and won 15M coins, after {dry} rolls without one!")
    };
    let leads = |dry: u32| {
        format!(
            "6 on the Archfiend Dice and won 15M coins, after {dry} rolls without one, and now \
             leads the dice board!"
        )
    };
    let loss = "3 on the Archfiend Dice, -40 health.".to_string();
    for (name, rows, rolled, line) in [
        (
            "from the second place",
            vec![
                played("Steve", Normal, [0, 0, 30]),
                played("Alex", Normal, [0, 0, 20]),
            ],
            6,
            leads(30),
        ),
        (
            "from a shared first place with a later name",
            vec![
                played("Steve", Normal, [0, 0, 20]),
                played("Zoe", Normal, [0, 0, 20]),
            ],
            6,
            leads(20),
        ),
        (
            "from a shared first place",
            vec![
                played("Steve", Normal, [0, 0, 20]),
                played("Alex", Normal, [0, 0, 20]),
            ],
            6,
            leads(20),
        ),
        (
            "alone in first place already",
            vec![
                played("Steve", Normal, [15, 1, 4]),
                played("Alex", Normal, [0, 0, 20]),
            ],
            6,
            plain(4),
        ),
        (
            "to a shared first place with a later name",
            vec![
                played("Steve", Normal, [0, 0, 19]),
                played("Zoe", Normal, [15, 1, 4]),
            ],
            6,
            plain(19),
        ),
        (
            "to a shared first place",
            vec![
                played("Steve", Normal, [0, 0, 19]),
                played("Alex", Normal, [15, 1, 4]),
            ],
            6,
            plain(19),
        ),
        (
            "not enough",
            vec![
                played("Steve", Normal, [0, 0, 20]),
                played("Alex", High, [14, 2, 4]),
            ],
            6,
            plain(20),
        ),
        (
            "with the ninth roll",
            vec![
                played("Steve", Normal, [0, 0, 8]),
                played("Alex", Normal, [0, 0, 20]),
            ],
            6,
            plain(8),
        ),
        (
            "with the tenth roll",
            vec![played("Steve", Normal, [0, 0, 9])],
            6,
            leads(9),
        ),
        (
            "with a tenth roll that loses coins",
            vec![
                played("Steve", Normal, [0, 0, 9]),
                played("Alex", Normal, [0, 0, 40]),
            ],
            3,
            loss,
        ),
        (
            "below a player outside the guild",
            vec![
                played("Steve", Normal, [0, 0, 30]),
                played("Alex", Normal, [0, 0, 20]),
                played("Dave", High, [0, 20, 0]),
            ],
            6,
            plain(30),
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
                played("Dave", Dice::Normal, [0, 0, 20]),
                played("Alex", Dice::Normal, [0, 0, 20]),
            ],
        )
    };
    let (mut core, now) = dice_core(&MEMBERS, kept, &side(Dice::Normal, 6));
    assert_eq!(
        answers(&mut core, discord("Dave", "!dice"), now),
        "Dave rolled a 6 on the Archfiend Dice and won 15M coins, after 20 rolls without one, and \
         now leads the dice board!"
    );
}
