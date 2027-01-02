use super::motd::{
    after, answer_steps, changed, feed, motd_entry, motd_list, not_saved, officer, open_page,
    page_text, refusal,
};
use super::own_permissions::read_sent;
use super::panel::panel_of;
use super::*;

// The wall clock at ready_core's now: 2023-11-14 22:13:22 UTC.
const NOW: u64 = 1_700_000_002;
// 2023-11-14 23:00 UTC.
pub(super) const START: u64 = 1_700_002_800;
// 2023-11-15 00:00 UTC.
pub(super) const END: u64 = 1_700_006_400;

pub(super) fn wall(now: Instant, unix: u64) -> Instant {
    now + Duration::from_secs(unix - NOW)
}

pub(super) fn schedule(previous: Option<&[&str]>) -> MotdSchedule {
    MotdSchedule {
        lines: vec!["Event at 11!".into()],
        start: unix_time(START),
        end: Some(unix_time(END)),
        officer: NonZeroU64::new(7).unwrap(),
        previous: previous.map(|lines| lines.iter().map(|line| line.to_string()).collect()),
    }
}

// The officer fills the schedule form on the MOTD page, which shows "Welcome!".
fn fill(core: &mut Core, values: &[&str], now: Instant) -> Vec<Action> {
    open_page(core, now);
    feed(core, &motd_list(&["Welcome!"]), now);
    core.handle(officer("motd:schedule", &[], "b1"), now);
    core.handle(officer("motd:preview", values, "f1"), now)
}

fn scheduled(core: &mut Core, end: &str, now: Instant) -> Vec<Action> {
    fill(core, &["Event at 11!", "2023-11-14 23:00", end], now);
    core.handle(officer("motd:confirm", &[], "b2"), now)
}

pub(super) fn officer_posts(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::PostCard {
                channel: OFFICER_CHANNEL,
                card,
            } => Some(card_text(card)),
            _ => None,
        })
        .collect()
}

pub(super) fn saved(actions: &[Action]) -> Vec<&Option<MotdSchedule>> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Save(Part::MotdSchedule(schedule)) => Some(schedule),
            _ => None,
        })
        .collect()
}

#[test]
fn the_schedule_form_holds_the_motd_and_asks_for_the_times_in_utc() {
    let (mut core, now) = settled_core();
    open_page(&mut core, now);
    feed(&mut core, &motd_list(&["Welcome!", "Be nice"]), now);
    let field = |label: &str, value: &str, long, max_length, required| FormField {
        label: label.into(),
        value: value.into(),
        long,
        max_length,
        required,
    };
    assert_eq!(
        core.handle(officer("motd:schedule", &[], "b1"), now),
        [Action::PanelRespond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b1".into(),
            },
            response: PanelResponse::Form {
                id: format!("cfg:{}:motd:preview", super::panel::PANEL),
                title: "Schedule MOTD".into(),
                fields: vec![
                    field(
                        "One line each, at most 9 lines",
                        "Welcome!\nBe nice",
                        true,
                        4000,
                        true
                    ),
                    field(
                        "Start in UTC, such as 2026-12-24 18:00",
                        "",
                        false,
                        16,
                        true
                    ),
                    field("End in UTC, empty for no end", "", false, 16, false),
                ],
            },
        }]
    );
}

#[test]
fn an_officer_sets_shows_and_cancels_a_schedule() {
    let (mut core, now) = settled_core();
    let preview = fill(
        &mut core,
        &["Event at 11!", " 2023-11-14 23:00 ", "2023-11-15 00:00"],
        now,
    );
    let shown = page_text(panel_of(&preview));
    assert!(
        shown.contains("Starts <t:1700002800:f>\nEnds <t:1700006400:f>"),
        "{shown}"
    );
    assert!(shown.contains("```\n1. Event at 11!\n```"), "{shown}");
    assert!(saved(&preview).is_empty(), "{preview:?}");

    let confirmed = core.handle(officer("motd:confirm", &[], "b2"), now);
    assert_eq!(saved(&confirmed), [&Some(schedule(None))]);
    let panel = panel_of(&confirmed);
    let shown = page_text(panel);
    assert!(
        shown.contains("Set by <@7>.\nStarts <t:1700002800:f>\nEnds <t:1700006400:f>"),
        "{shown}"
    );
    assert!(
        panel.blocks.contains(&Block::Buttons(vec![PanelButton {
            id: format!("cfg:{}:motd:cancel", super::panel::PANEL),
            label: "Cancel schedule".into(),
            style: Style::Danger,
            disabled: false,
        }])),
        "{panel:?}"
    );
    assert_eq!(
        refusal(&core.handle(officer("motd:schedule", &[], "b3"), now)),
        "One schedule at a time. Cancel the scheduled MOTD first."
    );

    let cancelled = core.handle(officer("motd:cancel", &[], "b4"), now);
    assert_eq!(saved(&cancelled), [&None]);
    let shown = page_text(panel_of(&cancelled));
    assert!(
        shown.contains("Cancelled the schedule. The MOTD in the game stays as it is."),
        "{shown}"
    );
    assert!(!shown.contains("<t:1700002800:f>"), "{shown}");
    assert_eq!(
        sends_over_time(&mut core, vec![], wall(now, START)),
        [],
        "a cancelled schedule writes nothing"
    );
}

#[test]
fn the_form_refuses_times_it_cannot_read_and_an_end_before_the_start() {
    let unreadable = |which: &str| {
        format!(
            "Write the {which} in UTC as year-month-day hour:minute, for example 2026-12-24 18:00."
        )
    };
    let order = "The end must come after the start, for example start 2026-12-24 18:00 and end 2026-12-24 22:00.";
    let cases = [
        ("24.12.2023 23:00", "", Some(unreadable("start"))),
        ("tomorrow", "", Some(unreadable("start"))),
        ("2023-02-29 23:00", "", Some(unreadable("start"))),
        (
            "2023-11-14 23:00",
            "2023-11-14 24:00",
            Some(unreadable("end")),
        ),
        (
            "2023-11-14 23:00",
            "2023-13-01 10:00",
            Some(unreadable("end")),
        ),
        ("2023-11-15 00:00", "2023-11-14 23:00", Some(order.into())),
        ("2023-11-14 23:00", "2023-11-14 23:00", Some(order.into())),
        (
            "2023-11-14 21:00",
            "2023-11-14 22:00",
            Some("The end has passed, so this schedule would never start.".into()),
        ),
        ("2024-02-29 12:30", "", None),
    ];
    for (start, end, refused) in cases {
        let (mut core, now) = settled_core();
        let actions = fill(&mut core, &["Event at 11!", start, end], now);
        match refused {
            Some(text) => assert_eq!(refusal(&actions), text, "{start} {end}"),
            None => {
                let shown = page_text(panel_of(&actions));
                assert!(shown.contains("Starts <t:1709209800:f>\nNo end"), "{shown}");
            }
        }
    }
    let (mut core, now) = settled_core();
    let ten = (1..=10)
        .map(|number| format!("Line {number}"))
        .collect::<Vec<_>>()
        .join("\n");
    let actions = fill(&mut core, &[&ten, "2023-11-14 23:00", ""], now);
    assert_eq!(
        refusal(&actions),
        "The MOTD can have at most 9 lines. This one has 10."
    );
}

#[test]
fn the_scheduled_motd_is_written_at_the_start_and_the_motd_from_before_at_the_end() {
    let (mut core, now) = settled_core();
    scheduled(&mut core, "2023-11-15 00:00", now);
    assert_eq!(
        sends_over_time(&mut core, vec![], wall(now, START - 10)),
        [],
        "nothing before the start"
    );

    let start = wall(now, START);
    let read = core.handle(Event::Tick, start);
    assert_eq!(sends(read), [Action::SendInGame("g motd list".into())]);
    feed(&mut core, &motd_list(&["Welcome!"]), start);
    let (sent, actions) = answer_steps(&mut core, &["Set line #1 to 'Event at 11!'!"], start);
    assert_eq!(sent, ["g motd set 1 Event at 11!"]);
    assert_eq!(saved(&actions), [&Some(schedule(Some(&["Welcome!"])))]);
    assert_eq!(
        motd_entry(&actions),
        changed(&[
            ("Before", "```\n1. Welcome!\n```"),
            ("After", "```\n1. Event at 11!\n```"),
            ("By", "MOTD schedule, set by <@7>"),
            ("Schedule", "started"),
        ])
    );

    let end = wall(now, END);
    let read = core.handle(Event::Tick, end);
    assert_eq!(sends(read), [Action::SendInGame("g motd list".into())]);
    feed(&mut core, &motd_list(&["Event at 11!"]), end);
    let (sent, actions) = answer_steps(&mut core, &["Set line #1 to 'Welcome!'!"], end);
    assert_eq!(sent, ["g motd set 1 Welcome!"]);
    assert_eq!(saved(&actions), [&None]);
    assert_eq!(
        motd_entry(&actions),
        changed(&[
            ("Before", "```\n1. Event at 11!\n```"),
            ("After", "```\n1. Welcome!\n```"),
            ("By", "MOTD schedule, set by <@7>"),
            ("Schedule", "ended, and the old MOTD is back"),
        ])
    );
    assert_eq!(sends_over_time(&mut core, vec![], after(end, 10)), []);
}

// Hypixel closes the connection for a line over 255 bytes. "g motd set 1 " takes 13 of them, and
// "…" takes 3.
#[test]
fn a_motd_line_from_before_that_is_too_long_is_cut_when_the_schedule_ends() {
    let (mut core, now) = settled_core_with(Kept {
        motd_schedule: Some(schedule(Some(&[&"a".repeat(243)]))),
        ..Kept::default()
    });
    let end = wall(now, END);
    core.handle(Event::Tick, end);
    feed(&mut core, &motd_list(&["Event at 11!"]), end);
    let (sent, _) = answer_steps(&mut core, &["Set line #1 to 'a'!"], end);
    assert_eq!(sent, [format!("g motd set 1 {}…", "a".repeat(239))]);
}

#[test]
fn a_schedule_without_an_end_is_done_after_the_start() {
    let (mut core, now) = settled_core();
    scheduled(&mut core, "", now);
    let start = wall(now, START);
    core.handle(Event::Tick, start);
    feed(&mut core, &motd_list(&["Welcome!"]), start);
    let (_, actions) = answer_steps(&mut core, &["Set line #1 to 'Event at 11!'!"], start);
    assert_eq!(saved(&actions), [&None]);
    assert_eq!(
        motd_entry(&actions),
        changed(&[
            ("Before", "```\n1. Welcome!\n```"),
            ("After", "```\n1. Event at 11!\n```"),
            ("By", "MOTD schedule, set by <@7>"),
            ("Schedule", "started, and it stays"),
        ])
    );
}

// The start of the schedule counts, so an end still comes. The old MOTD isn't back after an end
// that Hypixel refused, and nothing tries again.
#[test]
fn a_refused_step_of_a_schedule_says_how_far_the_schedule_came() {
    let refused = "The Guild MOTD can only be 9 lines!";
    let cases = [
        (schedule(None), "started", START, "Welcome!", "Event at 11!"),
        (
            MotdSchedule {
                end: None,
                ..schedule(None)
            },
            "started",
            START,
            "Welcome!",
            "Event at 11!",
        ),
        (
            schedule(Some(&["Welcome!"])),
            "ended",
            END,
            "Event at 11!",
            "Welcome!",
        ),
    ];
    for (kept, shown, time, listed, wanted) in cases {
        let (mut core, now) = settled_core_with(Kept {
            motd_schedule: Some(kept),
            ..Kept::default()
        });
        let at = wall(now, time);
        core.handle(Event::Tick, at);
        feed(&mut core, &motd_list(&[listed]), at);
        let (sent, actions) = answer_steps(&mut core, &[refused], at);
        assert_eq!(sent, [format!("g motd set 1 {wanted}")]);
        let motd = format!("```\n1. {listed}\n```");
        assert_eq!(
            motd_entry(&actions),
            not_saved(&[
                ("Before", &motd),
                ("After", &motd),
                ("By", "MOTD schedule, set by <@7>"),
                ("Schedule", shown),
                ("Reason", refused),
            ])
        );
    }
}

#[test]
fn a_motd_changed_in_the_game_during_the_schedule_stays_and_officers_hear_why() {
    let (mut core, now) = settled_core_with(Kept {
        motd_schedule: Some(schedule(Some(&["Welcome!"]))),
        ..Kept::default()
    });
    let end = wall(now, END);
    let read = core.handle(Event::Tick, end);
    assert_eq!(sends(read), [Action::SendInGame("g motd list".into())]);
    let actions = feed(&mut core, &motd_list(&["Event moved to 12!"]), end);
    assert_eq!(saved(&actions), [&None]);
    assert_eq!(
        officer_posts(&actions),
        [
            "The scheduled MOTD ended, but someone changed the MOTD in the game meanwhile, so the bridge left it."
        ]
    );
    assert_eq!(sends_over_time(&mut core, actions, end), []);
}

#[test]
fn after_downtime_a_schedule_starts_late_or_is_skipped_when_its_end_passed() {
    // The bridge starts 10 minutes after the start.
    let (mut core, now) = ready_core_with((
        settings().with_wall_start(unix_time(START + 600 - 2)),
        Kept {
            motd_schedule: Some(schedule(None)),
            ..Kept::default()
        },
    ));
    feed_online_list(&mut core, now);
    feed(&mut core, &motd_list(&["Welcome!"]), now);
    let now = now + Duration::from_secs(1);
    assert_eq!(sends(core.handle(Event::Tick, now)), [read_sent()]);
    all_permissions(&mut core, now);
    let now = guild_info_answered(&mut core, now);
    let (sent, actions) = answer_steps(&mut core, &["Set line #1 to 'Event at 11!'!"], now);
    assert_eq!(sent, ["g motd set 1 Event at 11!"]);
    assert_eq!(saved(&actions), [&Some(schedule(Some(&["Welcome!"])))]);

    // The bridge starts a minute after the end.
    let mut core = core_from((
        settings().with_wall_start(unix_time(END + 60)),
        Kept {
            motd_schedule: Some(schedule(None)),
            ..Kept::default()
        },
    ));
    let start = Instant::now();
    let actions = core.handle(Event::Connected(Side::Minecraft), start);
    assert_eq!(saved(&actions), [&None]);
    assert_eq!(
        officer_posts(&actions),
        [
            "The scheduled MOTD from <t:1700002800:f> to <t:1700006400:f> didn't start, because the bridge was offline the whole time."
        ]
    );
    let sent = sends_over_time(&mut core, actions, start);
    assert!(
        !sent.contains(&Action::SendInGame("g motd list".into())),
        "{sent:?}"
    );
}
