use super::auto_links::STEVE;
use super::joining_page::{audit_texts, private_text};
use super::members_page::{
    BRIDGE_ACCOUNT, MOJANG_BRIDGE_ACCOUNT, edited, feed, fetches, list_of, listed,
};
use super::panel::{click, input, panel_of, text};
use super::player_directory::{BOB, guild_with};
use super::purge::{LONG_AGO, buttons};
use super::*;

pub(super) const ALEX: &str = "a1e0a1e0a1e0a1e0a1e0a1e0a1e0a1e0";
const CARL: &str = "ca410000ca410000ca410000ca410000";

// Steve is an officer, Carl is Elite, and Alex and Bob are members.
pub(super) fn ranked_list() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        line("                             -- Officer --"),
        listed("[VIP] Steve ●  ", &[false]),
        line("                             -- Elite --"),
        listed("[MVP] Carl ●  ", &[false]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  ", &[false, false]),
    ])
}

pub(super) fn members(rank_rules: Vec<RankRule>) -> Kept {
    Kept {
        rank_rules,
        ..seen_members(&[
            (ALEX, "Alex", LONG_AGO),
            (BOB, "Bob", LONG_AGO),
            (CARL, "Carl", LONG_AGO),
            (STEVE, "Steve", LONG_AGO),
        ])
    }
}

// Each member joined at 1680000000, 231 days before the tests' wall clock.
pub(super) fn guild() -> String {
    guild_with(&[
        (BRIDGE_ACCOUNT, 0),
        (ALEX, 60_000),
        (BOB, 10_000),
        (CARL, 90_000),
        (STEVE, 99_999),
    ])
}

// Written by hand in the shape of Hypixel's profiles endpoint, with one selected profile.
pub(super) fn profile(uuid: &str, experience: u64) -> String {
    format!(
        r#"{{"success":true,"profiles":[{{"cute_name":"Apple","selected":true,"members":{{"{uuid}":{{"leveling":{{"experience":{experience}}}}}}}}}]}}"#
    )
}

pub(super) fn rule(
    rank: &str,
    experience: Option<u32>,
    days: Option<u32>,
    level: Option<u32>,
) -> RankRule {
    RankRule {
        rank: rank.into(),
        experience,
        days,
        level,
    }
}

// The page is open, and the member list and the guild came. The actions are those of the list.
fn opened(start: (Settings, Kept)) -> (Core, Instant, Vec<Action>) {
    opened_with(start, ranked_list())
}

fn opened_with(start: (Settings, Kept), list: Vec<Event>) -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = ready_core_with(start);
    let opened = core.handle(
        input("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    let uuid = Fetch::UuidOfName("kristiaaaaaaaaan".into());
    core.handle(fetched(uuid, MOJANG_BRIDGE_ACCOUNT), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let listed = feed(&mut core, list, later);
    core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT.into()), &guild()),
        later,
    );
    (core, later, listed)
}

fn preview(core: &mut Core, now: Instant) -> String {
    text(panel_of(
        &core.handle(click("auto_ranks:save", &[], "b9"), now),
    ))
}

#[test]
fn admins_reach_the_page_from_the_members_page_and_officers_cannot_open_it() {
    let (mut core, now) = ready_core();
    let members = core.handle(input("open:members", &[], &[ADMIN_ROLE], false, "t1"), now);
    let button = (
        "Automatic ranks",
        "cfg:900:area:auto_ranks",
        Style::Secondary,
    );
    assert!(buttons(panel_of(&members)).contains(&button));
    let refused = core.handle(
        input("open:auto_ranks", &[], &[OFFICER_ROLE], false, "t2"),
        now,
    );
    assert_eq!(private_text(&refused), "Only admins can change settings.");
}

#[test]
fn admins_choose_ranks_and_set_conditions_which_count_only_after_the_preview_and_confirm() {
    let (mut core, now, _) = opened((settings(), members(Vec::new())));
    core.handle(click("auto_ranks:choose:Member", &[], "b1"), now);
    core.handle(click("auto_ranks:choose:Elite", &[], "b2"), now);
    let form = core.handle(click("auto_ranks:edit", &["Elite"], "b3"), now);
    let field = |label: &str| FormField {
        label: label.into(),
        value: "off".into(),
        long: false,
        max_length: 10,
        required: true,
    };
    assert_eq!(
        form,
        [Action::PanelRespond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b3".into(),
            },
            response: PanelResponse::Form {
                id: "cfg:900:auto_ranks:conditions:Elite".into(),
                title: "Conditions to reach Elite".into(),
                fields: vec![
                    field("Least guild experience in 7 days, or off"),
                    field("Least days in the guild, or off"),
                    field("Least SkyBlock level, or off"),
                ],
            },
        }]
    );
    let refused = core.handle(
        click("auto_ranks:conditions:Elite", &["lots", "off", "off"], "b4"),
        now,
    );
    assert_eq!(
        private_text(&refused),
        "Write a whole number above 0, such as 30, or off."
    );
    let changed = core.handle(
        click(
            "auto_ranks:conditions:Elite",
            &["50000", "OFF", "off"],
            "b5",
        ),
        now,
    );
    let shown = text(panel_of(&changed));
    assert!(
        shown.ends_with(
            "### Rules\nPress a rank to choose it, then pick a chosen rank to set the conditions to reach it.\n\
             **Elite** · 50,000 guild experience in 7 days\n\
             **Member** · no conditions, so its members only move up\n\
             -# The changes take effect after Save and Confirm."
        ),
        "{shown}"
    );
    assert!(
        !changed
            .iter()
            .any(|action| matches!(action, Action::Save(_)))
    );
    let saved = core.handle(click("auto_ranks:save", &[], "b6"), now);
    let panel = panel_of(&saved);
    assert!(
        text(panel).ends_with(
            "### Preview\n\
             **1 member would be promoted now.** Check the list, then confirm the rules.\n\
             **Alex** · Member → Elite"
        ),
        "{}",
        text(panel)
    );
    assert_eq!(
        buttons(panel)[1..3],
        [
            ("Confirm", "cfg:900:auto_ranks:confirm", Style::Success),
            ("Cancel", "cfg:900:auto_ranks:cancel", Style::Secondary),
        ]
    );
    let confirmed = core.handle(click("auto_ranks:confirm", &[], "b7"), now);
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(50_000), None, None),
    ];
    assert!(confirmed.contains(&Action::Save(Part::RankRules(rules))));
    assert_eq!(
        audit_texts(&confirmed),
        [
            "<@7> changed the rank rules from none to Member; Elite with 50,000 guild experience in 7 days."
        ]
    );
    // Automatic ranks are off, so nothing runs.
    let later = now + Duration::from_secs(1);
    assert_eq!(sends(core.handle(Event::Tick, later)), []);
}

#[test]
fn only_members_of_chosen_ranks_move_and_only_up() {
    // Carl's Elite asks for more than his 90,000 guild experience, and Steve has more as an
    // officer, a rank that nobody chose.
    let rules = vec![rule("Elite", Some(95_000), None, None)];
    let (mut core, now, _) = opened((settings(), members(rules)));
    assert!(preview(&mut core, now).ends_with("**No member would be promoted now.**"));
    core.handle(click("auto_ranks:cancel", &[], "b1"), now);
    core.handle(click("auto_ranks:choose:Member", &[], "b2"), now);
    core.handle(
        click("auto_ranks:conditions:Elite", &["5000", "200", "off"], "b3"),
        now,
    );
    assert!(preview(&mut core, now).ends_with(
        "**2 members would be promoted now.** Check the list, then confirm the rules.\n\
         **Alex** · Member → Elite\n\
         **Bob** · Member → Elite"
    ));
    core.handle(click("auto_ranks:cancel", &[], "b4"), now);
    core.handle(
        click("auto_ranks:conditions:Elite", &["5000", "232", "off"], "b5"),
        now,
    );
    // Carl meets the conditions of Member, a lower rank.
    core.handle(
        click("auto_ranks:conditions:Member", &["off", "1", "off"], "b6"),
        now,
    );
    assert!(preview(&mut core, now).ends_with("**No member would be promoted now.**"));
}

#[test]
fn the_preview_fills_in_as_levels_arrive_and_confirm_waits_for_every_level() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let (mut core, now, listed) = opened((settings(), members(rules)));
    let mut asked = fetches(&listed);
    asked.sort_by_key(|fetch| format!("{fetch:?}"));
    assert_eq!(
        asked,
        [&Fetch::Profiles(ALEX.into()), &Fetch::Profiles(BOB.into())]
    );
    let shown = preview(&mut core, now);
    assert!(
        shown.ends_with(
            "**No member would be promoted now.**\n\
             -# SkyBlock levels known for 0 of 2. The list fills in as they arrive."
        ),
        "{shown}"
    );
    let refused = core.handle(click("auto_ranks:confirm", &[], "b1"), now);
    assert_eq!(
        private_text(&refused),
        "The preview is not complete yet. Confirm once it shows every member."
    );
    let alex = core.handle(
        fetched(Fetch::Profiles(ALEX.into()), &profile(ALEX, 23_456)),
        now,
    );
    assert!(edited(&alex).ends_with(
        "**Alex** · Member → Elite\n\
         -# SkyBlock levels known for 1 of 2. The list fills in as they arrive."
    ));
    // Bob has no SkyBlock profile, so his level is 0.
    let bob = core.handle(
        fetched(
            Fetch::Profiles(BOB.into()),
            r#"{"success":true,"profiles":null}"#,
        ),
        now,
    );
    assert!(edited(&bob).ends_with("**Alex** · Member → Elite"));
    let confirmed = core.handle(click("auto_ranks:confirm", &[], "b2"), now);
    assert_eq!(audit_texts(&confirmed).len(), 1);
}

pub(super) const MOJANG_DAVE: &str = r#"{"id":"da7eda7eda7eda7eda7eda7eda7eda7e","name":"Dave"}"#;

// Dave joined after the guild data, so the directory and the join dates do not know him yet.
pub(super) fn list_with_dave() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        line("                             -- Officer --"),
        listed("[VIP] Steve ●  ", &[false]),
        line("                             -- Elite --"),
        listed("[MVP] Carl ●  ", &[false]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  Dave ●  ", &[false, false, false]),
    ])
}

#[test]
fn a_member_whom_the_directory_does_not_know_keeps_the_preview_from_complete() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ];
    let (mut core, now, _) = opened_with((settings(), members(rules)), list_with_dave());
    let saved = core.handle(click("auto_ranks:save", &[], "b1"), now);
    let panel = panel_of(&saved);
    assert!(
        text(panel).ends_with(
            "**Alex** · Member → Elite\n\
             **Bob** · Member → Elite\n\
             -# Mojang has not given the UUID of 1 member yet."
        ),
        "{}",
        text(panel)
    );
    assert!(
        !buttons(panel)
            .iter()
            .any(|(label, _, _)| *label == "Confirm")
    );
    let found = core.handle(fetched(Fetch::UuidOfName("dave".into()), MOJANG_DAVE), now);
    let shown = edited(&found);
    assert!(
        shown.ends_with(
            "**Bob** · Member → Elite\n\
             -# 1 member has no join date yet, so the days in the guild cannot move them."
        ),
        "{shown}"
    );
    let confirmed = core.handle(click("auto_ranks:confirm", &[], "b2"), now);
    assert_eq!(audit_texts(&confirmed).len(), 1);
}
