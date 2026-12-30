use super::dice_rolls::{answers, side};
use super::fun::{numbers, steve_types};
use super::interaction_answers::slash_with;
use super::members_page::{feed, list_of, listed};
use super::next_ranks::answer_card;
use super::panel::{open, panel_press};
use super::player_links::{directory_knows, link, uuid_for};
use super::*;

// The UTC day of the tests, and the time until the next one is 1 h 46 min.
const TODAY: u32 = 19_675;

pub(super) fn on() -> Settings {
    settings().with_chips(true)
}

pub(super) fn account(player: &str, balance: u64) -> ChipAccount {
    ChipAccount {
        uuid: uuid_for(player),
        balance,
        online_parts: 0,
        last_daily: None,
        streak: 0,
    }
}

// The member list shows Steve online and the others offline, and Dave is outside the guild.
pub(super) fn chips_core(
    settings: Settings,
    members: &[&str],
    chips: Vec<ChipAccount>,
    script: &[(u32, u32)],
) -> (Core, Instant) {
    let mut known = members.to_vec();
    known.push("Dave");
    let kept = Kept {
        player_names: directory_knows(&known),
        links: vec![link(7, "Steve")],
        chips,
        ..Kept::default()
    };
    let (mut core, now) = ready_core_with((settings, kept, numbers(script)));
    let names: String = members.iter().map(|name| format!("{name} ●  ")).collect();
    let online: Vec<bool> = members.iter().map(|name| *name == "Steve").collect();
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed(&names, &online),
    ]);
    feed(&mut core, list, now);
    all_permissions(&mut core, now);
    let settled = guild_info_answered(&mut core, now);
    (core, settled)
}

const MEMBERS: [&str; 3] = ["Steve", "Alex", "Bob"];

fn saves(actions: &[Action]) -> Vec<Vec<ChipAccount>> {
    let rows = actions.iter().filter_map(|action| match action {
        Action::Save(Part::Chips(changes)) => Some(changes.written.clone()),
        _ => None,
    });
    rows.collect()
}

// What Steve gets in the game for a command, and the accounts that it saves.
fn steve(
    chips: Vec<ChipAccount>,
    script: &[(u32, u32)],
    typed: &str,
) -> (String, Vec<Vec<ChipAccount>>) {
    steve_with(on(), chips, script, typed)
}

fn steve_with(
    settings: Settings,
    chips: Vec<ChipAccount>,
    script: &[(u32, u32)],
    typed: &str,
) -> (String, Vec<Vec<ChipAccount>>) {
    let (mut core, now) = chips_core(settings, &MEMBERS, chips, script);
    let actions = core.handle(steve_types(typed), now);
    let saved = saves(&actions);
    let sent = sends_over_time(&mut core, actions, now);
    let [Action::SendInGame(line)] = sent.as_slice() else {
        panic!("{typed}: {sent:?}");
    };
    (line.strip_prefix("gc ").expect(line).into(), saved)
}

#[test]
fn a_daily_grows_with_each_day_in_a_row_and_comes_once_a_day() {
    for (last_daily, streak, chips, days, line) in [
        (None, 0, 250, 1, "got 250 chips, and now has 750."),
        (
            Some(TODAY - 1),
            1,
            300,
            2,
            "got 300 chips for day 2 in a row, and now has 800.",
        ),
        (
            Some(TODAY - 1),
            5,
            500,
            6,
            "got 500 chips for day 6 in a row, and now has 1,000.",
        ),
        (
            Some(TODAY - 1),
            30,
            500,
            31,
            "got 500 chips for day 31 in a row, and now has 1,000.",
        ),
        (
            Some(TODAY - 2),
            30,
            250,
            1,
            "got 250 chips, and now has 750.",
        ),
    ] {
        let before = ChipAccount {
            last_daily,
            streak,
            ..account("Steve", 500)
        };
        let after = ChipAccount {
            last_daily: Some(TODAY),
            streak: days,
            ..account("Steve", 500 + chips)
        };
        let (answer, saved) = steve(vec![before], &[], "!daily");
        assert_eq!(answer, format!("Steve {line}"));
        assert_eq!(saved, [[after]], "{line}");
    }
    let claimed = ChipAccount {
        last_daily: Some(TODAY),
        streak: 3,
        ..account("Steve", 500)
    };
    let (answer, saved) = steve(vec![claimed], &[], "!daily");
    assert_eq!(answer, "Steve, your next daily comes in 1h 46m.");
    assert!(saved.is_empty(), "{saved:?}");
}

#[test]
fn an_admin_can_change_the_daily_chips() {
    let (answer, saved) = steve_with(on().with_daily_chips(Some(80)), vec![], &[], "!daily");
    assert_eq!(answer, "Steve got 80 chips, and now has 580.");
    assert_eq!(saved.len(), 1, "{saved:?}");
}

#[test]
fn no_answer_names_the_daily_while_it_is_off() {
    let off = || on().with_daily_chips(None);
    for (typed, line) in [
        ("!bet flip 501", "Steve, you only have 500 chips."),
        ("!baltop", "Nobody has used chips yet."),
    ] {
        assert_eq!(steve_with(off(), vec![], &[], typed).0, line);
    }
    let (mut core, now) = chips_core(off(), &MEMBERS, vec![], &[]);
    let actions = core.handle(steve_types("!daily"), now);
    assert!(saves(&actions).is_empty(), "{actions:?}");
    assert_eq!(sends_over_time(&mut core, actions, now), []);
    let text = "Daily chips are off. An admin can turn them on in /config.";
    let later = now + Duration::from_secs(6);
    assert_eq!(
        core.handle(slash_with(OTHER_CHANNEL, "daily", &[]), later),
        [reply("t1", answer("Daily chips", text, RED), true)]
    );
}

#[test]
fn a_player_starts_with_500_chips_and_each_game_pays_its_win() {
    let [six, seven, one] = [6, 7, 1].map(|rolled| side(Dice::High, rolled));
    let spin = |reels: [u32; 3]| reels.map(|reel| (6, reel)).to_vec();
    let cases = [
        (
            "!bet flip 100",
            vec![(2, 0)],
            600,
            "flipped heads and won 100 chips, and now has 600.",
        ),
        (
            "!bet flip 1",
            vec![(2, 1)],
            499,
            "flipped tails and lost 1 chip, and now has 499.",
        ),
        (
            "!bet flip all",
            vec![(2, 1)],
            0,
            "flipped tails and lost 500 chips, and now has 0.",
        ),
        (
            "!bet high 100",
            six,
            1_800,
            "rolled a 6 on the High Class Archfiend Dice and won 1,300 chips, and now has 1,800.",
        ),
        (
            "!bet high 100",
            seven,
            5_400,
            "hit the jackpot with a 7 on the High Class Archfiend Dice and won 4,900 chips, and \
             now has 5,400.",
        ),
        (
            "!bet high 100",
            one,
            400,
            "rolled a 1 on the High Class Archfiend Dice and lost 100 chips, and now has 400.",
        ),
        (
            "!slots 100",
            spin([5, 5, 5]),
            4_400,
            "spun Diamond, Diamond, Diamond and won 3,900 chips, and now has 4,400.",
        ),
        (
            "!slots 100",
            spin([2, 0, 2]),
            500,
            "spun Gold, Coal, Gold and got the bet back, and now has 500.",
        ),
        (
            "!slots 100",
            spin([1, 3, 4]),
            400,
            "spun Iron, Redstone, Emerald and lost 100 chips, and now has 400.",
        ),
    ];
    for (typed, script, balance, line) in cases {
        let (answer, saved) = steve(vec![], &script, typed);
        assert_eq!(answer, format!("Steve {line}"));
        assert_eq!(saved, [[account("Steve", balance)]], "{typed}");
    }
}

// Each of the 216 results comes once, with a bet of 1 chip: the wins return 115 chips, and the 90
// pairs return 90.
#[test]
fn the_slots_return_205_of_216_chips() {
    let mut script = Vec::new();
    for reels in 0..216 {
        script.extend([(6, reels / 36), (6, reels / 6 % 6), (6, reels % 6)]);
    }
    let no_pay = on().with_chips_per_hour(None);
    let start = vec![account("Steve", 1_000)];
    let (mut core, now) = chips_core(no_pay, &MEMBERS, start, &script);
    let mut last = Vec::new();
    for spin in 0..216 {
        let at = now + Duration::from_secs(11 * spin);
        let saved = saves(&core.handle(steve_types("!slots 1"), at));
        assert_eq!(saved.len(), 1, "spin {spin}");
        last = saved;
    }
    assert_eq!(last, [[account("Steve", 989)]]);
}

#[test]
fn a_bet_that_the_player_cannot_make_changes_nothing() {
    let amount = ", say how many chips, such as";
    for (typed, line) in [
        (
            "!bet flip 501",
            ", you only have 500 chips. Get more with !daily.".to_string(),
        ),
        (
            "!pay Alex 1,000",
            ", you only have 500 chips. Get more with !daily.".into(),
        ),
        (
            "!bet flip",
            format!("{amount} !bet flip 100 or !bet flip all."),
        ),
        (
            "!bet high 0",
            format!("{amount} !bet high 100 or !bet high all."),
        ),
        ("!slots -5", format!("{amount} !slots 100 or !slots all.")),
        (
            "!pay Alex",
            format!("{amount} !pay PolarBlunk 100 or !pay PolarBlunk all."),
        ),
        (
            "!bet poker 5",
            ", bet with !bet flip 100 or !bet high 100.".into(),
        ),
    ] {
        let (answer, saved) = steve(vec![], &[], typed);
        assert_eq!(answer, format!("Steve{line}"));
        assert!(saved.is_empty(), "{typed}: {saved:?}");
    }
    let (answer, saved) = steve(vec![account("Steve", 0)], &[], "!slots all");
    let line = "Steve, you only have 0 chips. Get more with !daily.";
    assert_eq!(answer, line);
    assert!(saved.is_empty(), "{saved:?}");
}

#[test]
fn a_payment_moves_chips_between_two_players_in_one_save() {
    // Dave is outside the guild.
    for to in ["Alex", "Dave"] {
        let (answer, saved) = steve(vec![], &[], &format!("!pay {to} 200"));
        let line = format!("Steve paid {to} 200 chips, and now has 300.");
        assert_eq!(answer, line);
        assert_eq!(saved, [[account("Steve", 300), account(to, 700)]]);
    }
    let (answer, saved) = steve(vec![], &[], "!pay Steve 200");
    assert_eq!(answer, "You can't pay yourself.");
    assert!(saved.is_empty(), "{saved:?}");
}

#[test]
fn nobody_can_pay_the_bridge_account() {
    let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[]);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let actions = core.handle(steve_types("!pay TIDEWATERRRRRRRR 200"), now);
    assert!(saves(&actions).is_empty(), "{actions:?}");
    let sent = sends_over_time(&mut core, actions, now);
    let refusal = gc("You can't pay the bridge account.");
    assert!(sent.contains(&refusal), "{sent:?}");
}

#[test]
fn a_corrected_name_works_three_seconds_after_the_wrong_one() {
    for (wrong, right, line) in [
        (
            "!pay Alxe 200",
            "!pay Alex 200",
            "Steve paid Alex 200 chips, and now has 300.",
        ),
        ("!bal Alxe", "!bal Alex", "Alex has 500 chips."),
    ] {
        let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[]);
        let mut asked = core.handle(steve_types(wrong), now);
        asked.extend(core.handle(no_player("alxe"), now));
        assert!(saves(&asked).is_empty(), "{asked:?}");
        let unknown = gc("No player is named Alxe.");
        assert!(asked.contains(&unknown), "{asked:?}");
        core.handle(echo("No player is named Alxe."), now);
        let later = now + Duration::from_secs(3);
        let actions = core.handle(steve_types(right), later);
        let sent = sends_over_time(&mut core, actions, later);
        assert!(sent.contains(&gc(line)), "{sent:?}");
    }
}

// Mojang's answer for a name can come after the payer spent the chips.
#[test]
fn a_payment_that_waits_for_a_name_cannot_spend_chips_twice() {
    let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[(2, 1)]);
    let asked = core.handle(steve_types("!pay Zoe 500"), now);
    assert!(saves(&asked).is_empty(), "{asked:?}");
    let lost = core.handle(steve_types("!bet flip 500"), now);
    assert_eq!(saves(&lost), [[account("Steve", 0)]]);
    let found = core.handle(super::player_links::mojang("Zoe"), now);
    assert!(saves(&found).is_empty(), "{found:?}");
    let sent = sends_over_time(&mut core, found, now);
    let refusal = gc("Steve only has 0 chips.");
    assert!(sent.contains(&refusal), "{sent:?}");
}

#[test]
fn an_hour_online_pays_the_hourly_chips() {
    // 7 chips an hour are no whole number of chips in any minute.
    for per_hour in [7, 100] {
        let settings = on().with_chips_per_hour(Some(per_hour));
        let (mut core, now) = chips_core(settings, &MEMBERS, vec![], &[]);
        let mut last = Vec::new();
        for minute in 1..=60 {
            let at = now + Duration::from_secs(60 * minute);
            // A second login line of a member who is online already pays nothing more.
            let mut actions = core.handle(line("Guild > Steve joined."), at);
            actions.extend(core.handle(Event::Tick, at));
            for rows in saves(&actions) {
                last = rows;
            }
        }
        let [row] = last.as_slice() else {
            panic!("only Steve is online: {last:?}");
        };
        assert_eq!((row.uuid, row.balance), (STEVE, 500 + u64::from(per_hour)));
    }
}

#[test]
fn a_logout_and_a_lost_connection_stop_the_hourly_chips() {
    let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[]);
    core.handle(Event::Tick, now + Duration::from_secs(60 * 60));
    let after = |minutes: u64| now + Duration::from_secs(60 * (60 + minutes));
    core.handle(line("Guild > Steve left."), after(1));
    assert!(saves(&core.handle(Event::Tick, after(3))).is_empty());
    core.handle(line("Guild > Steve joined."), after(4));
    assert_eq!(saves(&core.handle(Event::Tick, after(5))).len(), 1);
    core.handle(Event::Disconnected(Side::Minecraft), after(6));
    assert!(saves(&core.handle(Event::Tick, after(8))).is_empty());
}

#[test]
fn nobody_earns_chips_while_they_or_their_hourly_pay_are_off() {
    for (settings, earns) in [
        (settings(), false),
        (on().with_chips_per_hour(None), false),
        (on(), true),
    ] {
        let (mut core, now) = chips_core(settings, &MEMBERS, vec![], &[]);
        let mut saved = Vec::new();
        for minute in 1..=5 {
            let at = now + Duration::from_secs(60 * minute);
            saved.extend(saves(&core.handle(Event::Tick, at)));
        }
        assert_eq!(!saved.is_empty(), earns, "{saved:?}");
    }
}

// Steve is online for the five minutes before, which pay nothing. The minute after pays 100 / 60
// chips.
#[test]
fn chips_that_turn_on_pay_only_from_then_on() {
    let (mut core, now) = chips_core(settings(), &MEMBERS, vec![], &[]);
    let at = |minute: u64| now + Duration::from_secs(60 * minute);
    for minute in 1..=5 {
        core.handle(Event::Tick, at(minute));
    }
    open(&mut core, at(5));
    let on = core.handle(panel_press("toggle:chips.enabled", &[], "b1"), at(5));
    assert!(saves(&on).is_empty(), "{on:?}");
    let steve = ChipAccount {
        online_parts: 2_400_000,
        ..account("Steve", 501)
    };
    assert_eq!(saves(&core.handle(Event::Tick, at(6))), [[steve]]);
}

#[test]
fn the_board_and_a_balance_show_the_chips_in_the_game_and_on_discord() {
    let rows = || {
        vec![
            account("Steve", 1_250),
            account("Alex", 40_000),
            account("Bob", 1_250),
        ]
    };
    for (typed, expected) in [
        (
            "!baltop",
            "Most chips of those who used them, #1 Alex 40K, #2 Bob 1.3K, #2 Steve 1.3K",
        ),
        ("!balance", "Steve has 1,250 chips."),
        ("!bal Alex", "Alex has 40,000 chips."),
    ] {
        assert_eq!(steve(rows(), &[], typed).0, expected);
    }
    let (mut core, now) = chips_core(on(), &MEMBERS, rows(), &[]);
    let card = answer_card(core.handle(slash_with(OTHER_CHANNEL, "baltop", &[]), now));
    let board = "#1 Alex · 40,000 chips\n#2 Bob · 1,250 chips\n#2 Steve · 1,250 chips\n\
                 -# Only players who have earned or used chips are on the board.";
    assert_eq!(card, answer("Most chips", board, GREEN));
    let card = answer_card(core.handle(slash_with(OTHER_CHANNEL, "balance", &[""]), now));
    assert_eq!(card, answer("Balance", "Steve has 1,250 chips.", GREEN));
    let nobody = "Nobody has used chips yet. Start with !daily.";
    assert_eq!(steve(vec![], &[], "!baltop").0, nobody);
}

// Discord messages of the tests come from member 9, who has no link.
#[test]
fn a_member_without_a_link_has_no_chips() {
    for typed in [
        "!balance",
        "!daily",
        "!bet flip 5",
        "!slots 5",
        "!pay Bob 5",
    ] {
        let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[]);
        assert_eq!(
            answers(&mut core, discord("Alice", typed), now),
            "Alice, link your Minecraft account with /link first. Then you can use chips.",
            "{typed}"
        );
    }
}

#[test]
fn the_commands_do_nothing_until_an_admin_turns_chips_on() {
    for (name, title) in [
        ("balance", "Balance"),
        ("daily", "Daily chips"),
        ("baltop", "Most chips"),
        ("pay", "Pay"),
        ("bet", "Bet"),
        ("slots", "Slots"),
    ] {
        let (mut core, now) = settled_core_with((settings(), knows_steve()));
        let actions = core.handle(steve_types(&format!("!{name}")), now);
        assert_eq!(sends_over_time(&mut core, actions, now), [], "{name}");
        let later = now + Duration::from_secs(6);
        let text = "Chips are off. An admin can turn them on in /config.";
        assert_eq!(
            core.handle(slash_with(OTHER_CHANNEL, name, &[""]), later),
            [reply("t1", answer(title, text, RED), true)]
        );
    }
}
