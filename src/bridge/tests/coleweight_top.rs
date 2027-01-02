use super::auto_rank_runs::logged_in;
use super::auto_ranks::members;
use super::board_heads::plain_places;
use super::coleweight_rounds::{leaderboards_on, round, weights};
use super::fun::steve_types;
use super::interaction_answers::slash_with;
use super::*;

fn first_round(rows: &[(PlayerUuid, f64)]) -> (Core, Instant) {
    let (mut core, now, started) = logged_in((leaderboards_on(), members(vec![])));
    let end = round(&mut core, started, now, weights(rows));
    (core, end.at)
}

// The line that the command brings into the game.
pub(super) fn in_game(core: &mut Core, command: &str, now: Instant) -> String {
    super::dice_rolls::answers(core, steve_types(command), now)
}

// The text of the card that a member gets for /coleweighttop.
pub(super) fn on_discord(core: &mut Core, period: &str, now: Instant) -> String {
    let event = slash_with(OTHER_CHANNEL, "coleweighttop", &[period]);
    let actions = without_saves(core.handle(event, now));
    let [
        Action::Respond {
            response: Response::Card(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    plain_places(&card.sections.join("\n"))
}

const WEIGHTS: [(PlayerUuid, f64); 4] =
    [(ALEX, 1_500.5), (STEVE, 727.59), (BOB, 727.59), (CARL, 3.0)];

#[test]
fn cw_top_names_the_first_members_by_weight_in_the_game() {
    let (mut core, now) = first_round(&WEIGHTS);
    assert_eq!(
        in_game(&mut core, "!cw top", now),
        "Top coleweight, #1 Alex 1,500.5, #2 Bob 727.59, #2 Steve 727.59, #4 Carl 3"
    );
}

#[test]
fn cwtop_is_a_short_name_of_cw_top() {
    let (mut core, now) = first_round(&WEIGHTS);
    assert_eq!(
        in_game(&mut core, "!cwtop", now),
        "Top coleweight, #1 Alex 1,500.5, #2 Bob 727.59, #2 Steve 727.59, #4 Carl 3"
    );
}

#[test]
fn coleweighttop_on_discord_shows_the_card_with_shared_places() {
    let (mut core, now) = first_round(&WEIGHTS);
    assert_eq!(
        on_discord(&mut core, "", now),
        "### Coleweight top\n\
         #1 **Alex** · 1,500.5\n#2 **Bob** · 727.59\n#2 **Steve** · 727.59\n#4 **Carl** · 3\n\
         -# Last daily read <t:1700000002:R>"
    );
}

fn steve_core(settings: Settings) -> (Core, Instant) {
    let kept = Kept {
        player_names: super::player_links::directory_knows(&["Steve"]),
        ..Kept::default()
    };
    settled_core_with((settings, kept))
}

fn told(settings: Settings, period: &str) -> String {
    let (mut core, now) = settled_core_with(settings);
    on_discord_privately(&mut core, period, now)
}

fn on_discord_privately(core: &mut Core, period: &str, now: Instant) -> String {
    let event = slash_with(OTHER_CHANNEL, "coleweighttop", &[period]);
    match without_saves(core.handle(event, now)).as_slice() {
        [
            Action::Respond {
                response: Response::PrivateCard(card),
                ..
            },
        ] => card.sections.join("\n"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_slash_command_names_the_switch_that_is_off() {
    assert_eq!(
        told(super::coleweight::coleweight_on(), "week"),
        "**Coleweight top**\nColeweight leaderboards are off. An admin can turn them on in /config."
    );
    let hidden = settings().with_coleweight_leaderboards(true);
    assert_eq!(
        told(hidden, ""),
        "**Coleweight top**\nColeweight is off. An admin can turn it on in /config."
    );
}

#[test]
fn the_words_after_cw_are_only_chat_while_the_leaderboards_are_off() {
    for command in ["!cw top", "!cw week", "!cw month", "!coleweighttop"] {
        let (mut core, now) = steve_core(super::coleweight::coleweight_on());
        let actions = core.handle(steve_types(command), now);
        assert_eq!(super::coleweight::asked(&actions), [], "{command}");
        assert_eq!(sends_over_time(&mut core, actions, now), [], "{command}");
    }
}

#[test]
fn help_names_the_switch_that_is_off() {
    let line = |settings: Settings| {
        let (mut core, now) = steve_core(settings);
        in_game(&mut core, "!help cw top", now)
    };
    assert_eq!(
        line(super::coleweight::coleweight_on()),
        "Coleweight leaderboards are off. An admin can turn them on."
    );
    assert_eq!(
        line(settings().with_coleweight_leaderboards(true)),
        "Coleweight is off. An admin can turn it on."
    );
    assert_eq!(
        line(leaderboards_on()),
        "!coleweighttop [period]. Show the guild by coleweight, or by the gain of 7 or 30 days. The short name is !cwtop."
    );
}

// A guild of 13 whose members have 1 to 13 coleweight, from player_01 to player_13.
pub(super) fn guild_of_13(also: impl FnOnce(&[PlayerUuid], &mut Kept)) -> (Core, Instant) {
    guild_of_13_named(|index| format!("player_{index:02}"), also)
}

// The same guild with these names for the members 1 to 13.
pub(super) fn guild_of_13_named(
    name: impl Fn(u32) -> String,
    also: impl FnOnce(&[PlayerUuid], &mut Kept),
) -> (Core, Instant) {
    guild_of(13, name, also)
}

// The same guild with this many members.
pub(super) fn guild_of(
    members: u32,
    name: impl Fn(u32) -> String,
    also: impl FnOnce(&[PlayerUuid], &mut Kept),
) -> (Core, Instant) {
    let players: Vec<(PlayerUuid, String)> = (1..=members)
        .map(|index| (player_uuid(&format!("{index:032x}")), name(index)))
        .collect();
    let rows: Vec<(PlayerUuid, &str, u64)> = (players.iter())
        .map(|(uuid, name)| (*uuid, name.as_str(), super::purge::LONG_AGO))
        .collect();
    let mut kept = Kept {
        coleweight: ColeweightHistory {
            last_round: Some(wall(0)),
            profiles: (players.iter())
                .zip(1_u32..)
                .map(|((uuid, _), weight)| ProfileWeight {
                    uuid: *uuid,
                    profile: "Apple".into(),
                    weight: weight.into(),
                    at: wall(0),
                })
                .collect(),
            ..ColeweightHistory::default()
        },
        ..seen_members(&rows)
    };
    let uuids: Vec<PlayerUuid> = players.iter().map(|(uuid, _)| *uuid).collect();
    also(&uuids, &mut kept);
    let names: String = players
        .iter()
        .map(|(_, name)| format!("{name} ●  "))
        .collect();
    let list = super::members_page::list_of(vec![
        line("                             -- Guild Master --"),
        super::members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        super::members_page::listed(&names, &vec![false; players.len()]),
    ]);
    let (core, now, _) =
        super::auto_rank_runs::logged_in_with((leaderboards_on(), kept), &GUILD_MASTER, list);
    (core, now)
}

// Discord shows a long list in one card.
#[test]
fn the_card_of_a_big_guild_shows_the_first_ten() {
    let (mut core, now) = guild_of_13(|_, _| {});
    let card = on_discord(&mut core, "", now);
    assert!(
        card.starts_with("### Coleweight top\n#1 **player\\_13** · 13\n"),
        "{card}"
    );
    assert!(
        card.contains("\n#10 **player\\_04** · 4\n-# 3 more members"),
        "{card}"
    );
}

// What a press on a button of the card answers with.
fn pressed(core: &mut Core, button: &str, now: Instant) -> Vec<String> {
    let mut actions = core.handle(super::player_links::press(button, 7), now);
    match actions.remove(0) {
        Action::Respond {
            response: Response::PrivateCard(card) | Response::UpdateCard(card),
            ..
        } => card.sections.iter().map(|one| plain_places(one)).collect(),
        other => panic!("{other:?}"),
    }
}

// The button of the card for this period.
fn full_button(core: &mut Core, period: &str, now: Instant) -> Vec<String> {
    let event = slash_with(OTHER_CHANNEL, "coleweighttop", &[period]);
    match core.handle(event, now).remove(0) {
        Action::Respond {
            response: Response::Card(card),
            ..
        } => card.buttons.into_iter().map(|button| button.id).collect(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_full_standings_show_every_weight_and_the_place_of_the_reader() {
    // The member with ID 7 is player_02.
    let (mut core, now) = guild_of_13(|members, kept| {
        kept.links = vec![Link {
            discord: NonZeroU64::new(7).unwrap(),
            uuid: members[1],
        }];
    });
    let buttons = full_button(&mut core, "", now);
    assert_eq!(buttons, ["standings:weights"]);
    let shown = pressed(&mut core, &buttons[0], now);
    assert_eq!(
        shown[0],
        "### Coleweight top\nYou are **#12** with 2 coleweight."
    );
    let rows: Vec<&str> = shown[1].lines().collect();
    assert_eq!(rows.len(), 13);
    assert_eq!(rows[0], "#1 **player\\_13** · 13");
    assert_eq!(rows[11], "#12 **player\\_02** · 2 ← you");
}

#[test]
fn the_full_standings_of_a_gain_name_its_days_and_a_short_history() {
    let day = Duration::from_secs(86_400);
    let (mut core, now) = guild_of_13(|members, kept| {
        kept.links = vec![Link {
            discord: NonZeroU64::new(7).unwrap(),
            uuid: members[12],
        }];
        let rows = members.iter().zip(1_u32..).flat_map(|(uuid, times)| {
            let row = |at, since, gain| ColeweightGain {
                uuid: *uuid,
                at,
                since,
                gain,
            };
            // The history of the last member is a day shorter than a week.
            let first = wall(0) - day * if times == 13 { 6 } else { 8 };
            [
                row(first, None, 0.0),
                row(wall(0), Some(wall(0) - day), f64::from(times)),
            ]
        });
        kept.coleweight.gains = rows.collect();
    });
    let buttons = full_button(&mut core, "week", now);
    assert_eq!(buttons, ["standings:week"]);
    let shown = pressed(&mut core, &buttons[0], now);
    assert_eq!(
        shown[0],
        "### Coleweight top · last 7 days\nYou are **#1** with a gain of 13."
    );
    assert!(
        shown[1].starts_with("#1 **player\\_13** · 13 in 6 days ← you\n#2 **player\\_12** · 12\n"),
        "{shown:?}"
    );
    assert_eq!(shown[2], "-# The last daily read was <t:1700000000:R>.");
    let later = now + Duration::from_secs(10);
    assert_eq!(full_button(&mut core, "month", later), ["standings:month"]);
    let month = pressed(&mut core, "standings:month", now);
    assert!(month[0].starts_with("### Coleweight top · last 30 days\n"));
}

#[test]
fn a_board_that_shows_everyone_has_no_button() {
    let (mut core, now) = first_round(&WEIGHTS);
    assert_eq!(full_button(&mut core, "", now), Vec::<String>::new());
}

// The card can be older than a restart, or than a change of the setting.
#[test]
fn the_button_of_an_old_card_says_why_there_are_no_standings() {
    let off = "Coleweight leaderboards are off. An admin can turn them on in /config.";
    let unread = "The bridge has not read the member list yet. Try again in a minute.";
    let (mut core, now) = settled_core_with(super::coleweight::coleweight_on());
    let shown = pressed(&mut core, "standings:weights", now);
    assert_eq!(shown, [format!("**Coleweight top**\n{off}")]);
    let (mut core, now) = ready_core_with(leaderboards_on());
    let shown = pressed(&mut core, "standings:week", now);
    assert_eq!(shown, [format!("**Coleweight top**\n{unread}")]);
    let (mut core, now) = settled_core_with(leaderboards_on());
    let shown = pressed(&mut core, "standings:weights", now);
    let none = "There are no coleweights yet. Hybridge reads every member once a day.";
    assert_eq!(shown, [format!("**Coleweight top**\n{none}")]);
}

#[test]
fn before_the_member_list_is_read_the_boards_say_so() {
    let days = |days: u64| wall(0) - Duration::from_secs(days * 86_400);
    let gained = |at, since, gain| ColeweightGain {
        uuid: ALEX,
        at,
        since,
        gain,
    };
    let kept = || Kept {
        coleweight: ColeweightHistory {
            last_round: Some(days(0)),
            profiles: vec![ProfileWeight {
                uuid: ALEX,
                profile: "Apple".into(),
                weight: 105.0,
                at: days(0),
            }],
            gains: vec![
                gained(days(1), None, 0.0),
                gained(days(0), Some(days(1)), 5.0),
            ],
            ..ColeweightHistory::default()
        },
        ..members(vec![])
    };
    let not_read = "The bridge has not read the member list yet. Try again in a minute.";
    for (command, period, known) in [
        ("!cw top", "", "Top coleweight, #1 Alex 105"),
        ("!cw week", "week", "Top coleweight (7d), #1 Alex +5 (1d)"),
        (
            "!cw month",
            "month",
            "Top coleweight (30d), #1 Alex +5 (1d)",
        ),
    ] {
        let (mut core, now) = ready_core_with((leaderboards_on(), kept()));
        assert_eq!(in_game(&mut core, command, now), not_read, "{command}");
        let later = now + Duration::from_secs(10);
        assert_eq!(
            on_discord(&mut core, period, later),
            format!("**Coleweight top**\n{not_read}")
        );
        let (mut core, now, _) = logged_in((leaderboards_on(), kept()));
        let line = in_game(&mut core, command, now);
        assert_eq!(line, known);
    }
}
