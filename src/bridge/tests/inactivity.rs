use super::members_page::{edited, feed, four_members, officer_opens};
use super::moderation::{officer_slash, refused, refused_with, slash_interaction};
use super::notice_dms::dm;
use super::panel::{panel_of, text};
use super::player_links::link;
use super::still_away::still_away_button;
use super::*;

const TWO_WEEKS: u64 = 14 * 86_400;

fn linked() -> Kept {
    Kept {
        links: vec![link(9, "Steve")],
        player_names: super::player_links::directory_knows(&["Steve"]),
        ..Kept::default()
    }
}

pub(super) fn member_slash(name: &str, arguments: &[&str]) -> Event {
    Event::SlashCommand(SlashCommand {
        interaction: slash_interaction("t1"),
        name: name.into(),
        arguments: arguments.iter().map(|&argument| argument.into()).collect(),
        channel: OTHER_CHANNEL,
        user: NonZeroU64::new(9).unwrap(),
        author: user("Alice"),
        roles: Vec::new(),
        manager: false,
        server: Some(SERVER),
    })
}

fn notice(reason: &str, until: SystemTime) -> InactivityNotice {
    InactivityNotice {
        member: NonZeroU64::new(9).unwrap(),
        reason: reason.into(),
        until,
    }
}

// The answer that confirms a change, with the large head of the player whom the notice is for.
pub(super) fn confirmed(player: PlayerUuid, sections: &[&str]) -> Card {
    Card {
        head: Some(CardHead::Thumbnail(player)),
        ..sectioned(sections, GREEN)
    }
}

fn answered(sections: &[&str]) -> Action {
    Action::Respond {
        interaction: slash_interaction("t1"),
        response: Response::PrivateCard(confirmed(STEVE, sections)),
    }
}

const AWAY: &str = "**Steve** will be inactive until <t:1701209602:f>, <t:1701209602:R>";

fn officer_post(color: u32, sections: &[&str]) -> Action {
    card_to(OFFICER_CHANNEL, sectioned(sections, color))
}

fn officer_posts(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| {
            matches!(action, Action::PostCard { channel, .. } if *channel == OFFICER_CHANNEL)
        })
        .collect()
}

#[test]
fn a_linked_member_sets_a_notice_that_the_officers_see() {
    let (mut core, now) = ready_core_with(linked());
    assert_eq!(
        core.handle(member_slash("inactivity", &["2 weeks", "vacation"]), now),
        [
            answered(&[
                "✅\u{2002}**Your inactivity notice is set.**\n\
                 It ends on <t:1701209602:f>, <t:1701209602:R>.\n\
                 **Reason** · vacation",
                "-# If you come back earlier, end it with `/back`.",
            ]),
            Action::Save(Part::InactivityNotices(vec![notice(
                "vacation",
                wall(2 + TWO_WEEKS)
            )])),
            officer_post(YELLOW, &[AWAY, "**Reason** · vacation"]),
        ]
    );
}

#[test]
fn a_notice_from_the_game_takes_the_duration_and_the_rest_as_the_reason() {
    let (mut core, now) = ready_core_with(linked());
    let actions = core.handle(
        line("Guild > [VIP] Steve [Member]: !inactivity 2 weeks off to the sea"),
        now,
    );
    assert!(
        actions.contains(&Action::Save(Part::InactivityNotices(vec![notice(
            "off to the sea",
            wall(2 + TWO_WEEKS)
        )]))),
        "{actions:?}"
    );
    assert_eq!(
        officer_posts(&actions),
        [&officer_post(
            YELLOW,
            &[AWAY, "**Reason** · off to the sea"]
        )]
    );
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Inactivity notice set for 14d.")]
    );
}

#[test]
fn a_reason_with_line_breaks_stays_on_one_line() {
    let (mut core, now) = ready_core_with(linked());
    let actions = core.handle(
        member_slash("inactivity", &["2 weeks", "off\nto the\n\n# sea"]),
        now,
    );
    assert!(
        actions.contains(&Action::Save(Part::InactivityNotices(vec![notice(
            "off to the # sea",
            wall(2 + TWO_WEEKS)
        )]))),
        "{actions:?}"
    );
}

// The slash command holds the reason to 100 characters, but a Discord message can hold 4,000.
#[test]
fn a_reason_over_100_characters_is_refused() {
    let (mut core, now) = ready_core_with(linked());
    let fits = format!("!inactivity 2w {}", "é".repeat(100));
    let actions = core.handle(discord("Alice", &fits), now);
    assert_eq!(officer_posts(&actions).len(), 1, "{actions:?}");
    let (mut core, now) = ready_core_with(linked());
    let long = format!("!inactivity 2w {}", "a".repeat(101));
    let actions = core.handle(discord("Alice", &long), now);
    assert_eq!(officer_posts(&actions), Vec::<&Action>::new());
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Save(Part::InactivityNotices(_)))),
        "{actions:?}"
    );
    assert!(sends_over_time(&mut core, actions, now).contains(&gc(
        "The reason is too long. Shorten it to 100 characters or fewer."
    )),);
}

#[test]
fn a_notice_without_a_reason_shows_only_its_end() {
    let (mut core, now) = ready_core_with(linked());
    let actions = core.handle(line("Guild > [VIP] Steve [Member]: !inactivity 2w"), now);
    assert_eq!(officer_posts(&actions), [&officer_post(YELLOW, &[AWAY])]);
    let (mut core, now) = ready_core_with(linked());
    let actions = core.handle(member_slash("inactivity", &["2w", ""]), now);
    let shown = "✅\u{2002}**Your inactivity notice is set.**\n\
                 It ends on <t:1701209602:f>, <t:1701209602:R>.";
    let small = "-# If you come back earlier, end it with `/back`.";
    assert_eq!(actions[0], answered(&[shown, small]));
}

#[test]
fn a_new_notice_replaces_the_old_one() {
    let (mut core, now) = ready_core_with(Kept {
        inactivity_notices: vec![notice("exams", wall(100))],
        ..linked()
    });
    let actions = core.handle(member_slash("inactivity", &["2 weeks", ""]), now);
    assert!(
        actions.contains(&Action::Save(Part::InactivityNotices(vec![notice(
            "",
            wall(2 + TWO_WEEKS)
        )]))),
        "{actions:?}"
    );
}

#[test]
fn a_second_notice_within_10_seconds_is_refused_and_changes_nothing() {
    let (mut core, now) = ready_core_with(linked());
    let asks = |reason| member_slash("inactivity", &["2 weeks", reason]);
    core.handle(asks("vacation"), now);
    assert_eq!(
        core.handle(asks("exams"), now + Duration::from_millis(9999)),
        [refused(
            "Inactivity notice",
            "Wait a few seconds before you use /inactivity again."
        )]
    );
    let later = core.handle(asks("exams"), now + Duration::from_secs(10));
    assert_eq!(officer_posts(&later).len(), 1, "{later:?}");
}

#[test]
fn a_notice_over_the_limit_is_refused_with_the_limit() {
    let cases = [
        (Duration::from_secs(30 * 86_400), "31d", "30d"),
        (Duration::from_secs(7 * 86_400), "2 weeks", "7d"),
    ];
    for (limit, duration, shown) in cases {
        let settings = settings().with_max_inactivity(limit);
        let (mut core, now) = ready_core_with((settings, linked()));
        let text = format!("The longest inactivity notice is {shown}. Pick a shorter one.");
        assert_eq!(
            core.handle(member_slash("inactivity", &[duration, ""]), now),
            [refused_with(refused_card(&text))],
            "{duration}"
        );
        let actions = core.handle(
            line(&format!(
                "Guild > [VIP] Steve [Member]: !inactivity {duration}"
            )),
            now + Duration::from_secs(10),
        );
        assert!(officer_posts(&actions).is_empty(), "{actions:?}");
        assert_eq!(
            sends_over_time(&mut core, actions, now + Duration::from_secs(10)),
            [gc(&text)]
        );
    }
}

#[test]
fn an_unreadable_duration_gets_examples() {
    let (mut core, now) = ready_core_with(linked());
    assert_eq!(
        core.handle(member_slash("inactivity", &["soon", ""]), now),
        [refused_with(refused_card(
            "Write the duration as numbers and units, for example 30m, 1h30m, 2 weeks, or 1 month."
        ))]
    );
}

#[test]
fn a_member_without_a_link_is_told_to_link_first() {
    let (mut core, now) = ready_core();
    let text = "Link your Minecraft account first, with /link on Discord.";
    assert_eq!(
        core.handle(member_slash("inactivity", &["2 weeks", ""]), now),
        [refused_with(refused_card(text))]
    );
    let mut actions = core.handle(line("Guild > [VIP] Steve [Member]: !inactivity 2w"), now);
    actions.extend(core.handle(super::player_links::mojang("Steve"), now));
    assert_eq!(sends_over_time(&mut core, actions, now), [gc(text)]);
}

#[test]
fn the_member_ends_the_notice_early() {
    let (mut core, now) = ready_core_with(Kept {
        inactivity_notices: vec![notice("vacation", wall(TWO_WEEKS))],
        ..linked()
    });
    assert_eq!(
        core.handle(member_slash("back", &[""]), now),
        [
            answered(&["✅\u{2002}**Your inactivity notice ended.**\nWelcome back!"]),
            Action::Save(Part::InactivityGraces(vec![InactivityGrace {
                member: NonZeroU64::new(9).unwrap(),
                until: wall(2 + 3 * 86_400),
            }])),
            Action::Save(Part::InactivityNotices(vec![])),
            officer_post(GREEN, &["**Steve** ended their inactivity notice"]),
        ]
    );
    assert_eq!(
        core.handle(member_slash("back", &[""]), now + Duration::from_secs(10)),
        [refused_with(refused_card(
            "You have no inactivity notice. Set one with the inactivity command before you go away."
        ))]
    );
}

#[test]
fn the_member_ends_the_notice_from_the_game() {
    let (mut core, now) = ready_core_with(Kept {
        inactivity_notices: vec![notice("vacation", wall(TWO_WEEKS))],
        ..linked()
    });
    let actions = core.handle(line("Guild > [VIP] Steve [Member]: !back"), now);
    assert!(
        actions.contains(&Action::Save(Part::InactivityNotices(vec![]))),
        "{actions:?}"
    );
    assert_eq!(
        officer_posts(&actions),
        [&officer_post(
            GREEN,
            &["**Steve** ended their inactivity notice"]
        )]
    );
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Your inactivity notice ended.")]
    );
}

#[test]
fn an_officer_removes_a_notice() {
    let (mut core, now) = ready_core_with(Kept {
        inactivity_notices: vec![notice("vacation", wall(TWO_WEEKS))],
        ..linked()
    });
    assert_eq!(
        core.handle(officer_slash("back", &["steve"], "t1"), now),
        [
            answered(&[
                "✅\u{2002}**Steve's inactivity notice ended.**",
                "-# Was set until <t:1701209600:f>",
            ]),
            Action::Save(Part::InactivityNotices(vec![])),
            officer_post(
                YELLOW,
                &[
                    "**Alice** ended the inactivity notice of **Steve**",
                    "-# Was set until <t:1701209600:f>",
                ]
            ),
        ]
    );
    assert_eq!(
        core.handle(officer_slash("back", &["Steve"], "t1"), now),
        [refused_with(refused_card(
            "Steve has no inactivity notice. Check the name, or see who is away on the Members page."
        ))]
    );
}

#[test]
fn only_officers_remove_the_notice_of_another_player() {
    let (mut core, now) = ready_core_with(Kept {
        inactivity_notices: vec![notice("vacation", wall(TWO_WEEKS))],
        links: vec![link(9, "Steve"), link(10, "Alex")],
        player_names: super::player_links::directory_knows(&["Steve", "Alex"]),
        ..Kept::default()
    });
    let text = "Only officers can end another player's notice.";
    let alex = Event::SlashCommand(SlashCommand {
        user: NonZeroU64::new(10).unwrap(),
        ..match member_slash("back", &["Steve"]) {
            Event::SlashCommand(command) => command,
            _ => unreachable!(),
        }
    });
    assert_eq!(core.handle(alex, now), [refused_with(refused_card(text))]);
    let actions = core.handle(line("Guild > [VIP] Alex [Member]: !back Steve"), now);
    assert_eq!(sends_over_time(&mut core, actions, now), [gc(text)]);
}

#[test]
fn a_notice_ends_by_itself_at_its_end() {
    let (mut core, now) = ready_core_with(Kept {
        inactivity_notices: vec![notice("vacation", wall(100))],
        ..linked()
    });
    let before = core.handle(Event::Tick, now + Duration::from_secs(97));
    assert!(
        !before
            .iter()
            .any(|action| matches!(action, Action::Save(Part::InactivityNotices(_)))),
        "{before:?}"
    );
    let after = core.handle(Event::Tick, now + Duration::from_secs(98));
    assert!(
        after.contains(&Action::Save(Part::InactivityNotices(vec![]))),
        "{after:?}"
    );
    assert!(officer_posts(&after).is_empty(), "{after:?}");
}

fn ended_dm(icon: bool, guild: &str) -> Action {
    let first = format!(
        "### Your inactivity notice in {guild} ended\n\
         If you're still away, press the button to set a new one."
    );
    let card = dm(
        YELLOW,
        icon,
        &[&first, "-# Linked account · Steve"],
        vec![still_away_button()],
    );
    Action::DirectMessage {
        member: NonZeroU64::new(9).unwrap(),
        card,
    }
}

fn dms(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| matches!(action, Action::DirectMessage { .. }))
        .collect()
}

#[test]
fn the_end_of_a_notice_sends_the_member_one_dm() {
    let kept = Kept {
        inactivity_notices: vec![notice("vacation", wall(100))],
        ..linked()
    };
    let (mut core, now) = ready_core_with((settings().with_server(Some(SERVER)), kept));
    let before = core.handle(Event::Tick, now + Duration::from_secs(97));
    assert_eq!(dms(&before), Vec::<&Action>::new());
    let ended = core.handle(Event::Tick, now + Duration::from_secs(98));
    assert_eq!(dms(&ended), [&ended_dm(false, "the guild")]);
    let after = core.handle(Event::Tick, now + Duration::from_secs(99));
    assert_eq!(dms(&after), Vec::<&Action>::new());
}

#[test]
fn a_notice_that_ended_while_the_bridge_was_off_sends_its_dm_at_the_start() {
    let kept_guild = KeptGuild {
        name: "Moonlit_Harbor".into(),
        members: vec![(STEVE, None)],
        question: None,
    };
    let mut core = core_from((
        settings().with_server(Some(SERVER)),
        Kept {
            inactivity_notices: vec![notice("vacation", unix_time(1_699_000_000))],
            kept_guild: Some(kept_guild),
            ..linked()
        },
    ));
    let started = core.handle(Event::Tick, Instant::now());
    assert_eq!(dms(&started), [&ended_dm(false, "Moonlit\\_Harbor")]);
}

#[test]
fn an_ended_notice_saves_its_grace_until_the_grace_ends() {
    let (mut core, now) = ready_core_with(Kept {
        inactivity_notices: vec![notice("vacation", wall(100))],
        ..linked()
    });
    let graces = |actions: Vec<Action>| {
        let mut saved = actions.into_iter().filter_map(|action| match action {
            Action::Save(Part::InactivityGraces(graces)) => Some(graces),
            _ => None,
        });
        saved.next()
    };
    let grace = InactivityGrace {
        member: NonZeroU64::new(9).unwrap(),
        until: wall(100 + 3 * 86_400),
    };
    let mut tick = |at: u64| graces(core.handle(Event::Tick, now + Duration::from_secs(at - 2)));
    assert_eq!(tick(100), Some(vec![grace]));
    assert_eq!(tick(101), None);
    assert_eq!(tick(99 + 3 * 86_400), None);
    assert_eq!(tick(100 + 3 * 86_400), Some(vec![]));
}

#[test]
fn a_restart_during_the_grace_sends_no_second_dm() {
    let mut core = core_from(Kept {
        inactivity_graces: vec![InactivityGrace {
            member: NonZeroU64::new(9).unwrap(),
            until: wall(TWO_WEEKS),
        }],
        ..linked()
    });
    let started = core.handle(Event::Tick, Instant::now());
    assert_eq!(dms(&started), Vec::<&Action>::new());
}

#[test]
fn the_members_page_shows_a_member_in_the_grace_as_not_away() {
    let (mut core, now) = ready_core_with(Kept {
        inactivity_notices: vec![notice("vacation", wall(100))],
        ..linked()
    });
    let steve = |page: String| {
        let row = page.lines().find(|line| line.contains("Steve"));
        row.unwrap().to_string()
    };
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let away = edited(&feed(&mut core, four_members(), later));
    assert_eq!(steve(away), "🟢 Steve · <@9> · away until <t:1700000100:f>");
    let ended = now + Duration::from_secs(200);
    core.handle(Event::Tick, ended);
    let page = officer_opens(&mut core, ended);
    assert_eq!(steve(text(panel_of(&page))), "🟢 Steve · <@9>");
}

// The directory knows the linked member by the name before the change, so the new name waits
// for Mojang.
fn renamed() -> Kept {
    Kept {
        links: vec![link(9, "Steve")],
        player_names: vec![PlayerName {
            uuid: STEVE,
            name: "OldSteve".into(),
            at: wall(0),
        }],
        ..Kept::default()
    }
}

#[test]
fn a_notice_from_a_new_name_waits_for_the_players_uuid() {
    let (mut core, now) = ready_core_with(renamed());
    let mut actions = core.handle(line("Guild > [VIP] Steve [Member]: !inactivity 2w"), now);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{actions:?}"
    );
    actions.extend(core.handle(super::player_links::mojang("Steve"), now));
    assert!(
        actions.contains(&Action::Save(Part::InactivityNotices(vec![notice(
            "",
            wall(2 + TWO_WEEKS)
        )]))),
        "{actions:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Inactivity notice set for 14d.")]
    );
}

#[test]
fn a_new_name_ends_the_notice_once_the_directory_answers() {
    let (mut core, now) = ready_core_with(Kept {
        inactivity_notices: vec![notice("vacation", wall(TWO_WEEKS))],
        ..renamed()
    });
    let mut actions = core.handle(line("Guild > [VIP] Steve [Member]: !back"), now);
    actions.extend(core.handle(super::player_links::mojang("Steve"), now));
    assert!(
        actions.contains(&Action::Save(Part::InactivityNotices(vec![]))),
        "{actions:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Your inactivity notice ended.")]
    );
}
