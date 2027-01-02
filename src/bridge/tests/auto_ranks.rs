use super::daily_run_requests::ASKED;
use super::joining_page::private_text;
use super::members_page::{BRIDGE_ACCOUNT, feed, list_of, listed};
use super::panel::{linked_pages, member_press, panel_of, panel_press, text};
use super::panel_redraws::other;
use super::player_directory::guild_with;
use super::purge::{LONG_AGO, buttons};
use super::setting_entries::audits;
use super::*;

// Steve is an officer, Carl is Elite, and Alex and Bob are members.
pub(super) fn ranked_list() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Officer --"),
        listed("[VIP] Steve ●  ", &[false]),
        line("                             -- Elite --"),
        listed("[MVP] Carl ●  ", &[false]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  ", &[false, false]),
    ])
}

// The stored join dates of members who joined this many days before the tests' wall clock.
pub(super) fn joined_days_ago(rows: &[(PlayerUuid, u64)]) -> Vec<JoinDate> {
    (rows.iter())
        .map(|&(uuid, days)| JoinDate {
            uuid,
            joined: wall(0) - Duration::from_secs(days * 86_400),
            celebrated: None,
        })
        .collect()
}

pub(super) fn members(rank_rules: Vec<RankRule>) -> Kept {
    Kept {
        rank_rules,
        join_dates: joined_days_ago(&[(ALEX, 231), (BOB, 231), (CARL, 231), (STEVE, 231)]),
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
pub(super) fn profile(uuid: PlayerUuid, experience: u64) -> String {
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
        ..RankRule::default()
    }
}

// The page is open, and the member list and the guild came. The actions are those of the list.
pub(super) fn opened(start: (Settings, Kept)) -> (Core, Instant, Vec<Action>) {
    opened_with(start, ranked_list())
}

pub(super) fn opened_with(
    start: (Settings, Kept),
    list: Vec<Event>,
) -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = ready_core_with(start);
    let opened = core.handle(
        member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let listed = feed(&mut core, list, later);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild()), later);
    let settled = guild_info_sent(&mut core, later);
    (core, settled, listed)
}

// The ranks that the menu offers to set conditions for.
fn condition_menu(panel: &Panel) -> Vec<&str> {
    panel
        .blocks
        .iter()
        .flat_map(|block| match block {
            Block::Select(Select::Choice { id, options, .. }) if id.ends_with(":edit") => {
                options.iter().map(|(label, _)| label.as_str()).collect()
            }
            _ => Vec::new(),
        })
        .collect()
}

// The second panel's form with these values.
fn other_form(control: &str, values: &[&str], token: &str) -> Event {
    let Event::Press(mut press) = other(control, token) else {
        unreachable!()
    };
    press.values = values.iter().map(|&value| value.into()).collect();
    Event::Press(press)
}

pub(super) fn preview(core: &mut Core, now: Instant) -> String {
    text(panel_of(
        &core.handle(panel_press("auto_ranks:save", &[], "b9"), now),
    ))
}

#[test]
fn admins_reach_the_page_from_the_members_topic_and_officers_cannot_open_it() {
    let (mut core, now) = ready_core();
    let topic = core.handle(
        member_press("open:members_topic", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    assert!(linked_pages(panel_of(&topic)).contains(&"auto_ranks".into()));
    let refused = core.handle(
        member_press("open:auto_ranks", &[], &[OFFICER_ROLE], false, "t2"),
        now,
    );
    assert_eq!(private_text(&refused), "Only admins can change settings.");
}

#[test]
fn admins_choose_ranks_and_set_conditions_which_count_only_after_the_preview_and_confirm() {
    let (mut core, now, _) = opened((settings(), members(Vec::new())));
    core.handle(panel_press("auto_ranks:choose:Member", &[], "b1"), now);
    core.handle(panel_press("auto_ranks:choose:Elite", &[], "b2"), now);
    let form = core.handle(panel_press("auto_ranks:edit", &["Elite"], "b3"), now);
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
                    field("Minimum guild experience in 7 days, or off"),
                    field("Minimum days in the guild, or off"),
                    field("Minimum SkyBlock level, or off"),
                    field("Coleweight top (100 = top 100), or off"),
                ],
            },
        }]
    );
    let refused = core.handle(
        panel_press("auto_ranks:conditions:Elite", &["lots", "off", "off"], "b4"),
        now,
    );
    assert_eq!(
        private_text(&refused),
        "Write a whole number above 0, such as 30, or off."
    );
    let changed = core.handle(
        panel_press("auto_ranks:conditions:Elite", &["OFF", "200", "off"], "b5"),
        now,
    );
    let shown = text(panel_of(&changed));
    assert!(
        shown.ends_with(
            "### Ladder\nPress a rank to add it. Each rank above the start needs a condition.\n\
             **Member** · Start\n\
             **Elite** · 200 days in the guild\n\
             -# Save and confirm to apply the changes."
        ),
        "{shown}"
    );
    assert_eq!(condition_menu(panel_of(&changed)), ["Elite"]);
    assert!(
        !changed
            .iter()
            .any(|action| matches!(action, Action::Save(_)))
    );
    let saved = core.handle(panel_press("auto_ranks:save", &[], "b6"), now);
    let panel = panel_of(&saved);
    assert!(
        text(panel).ends_with(
            "### Preview\n\
             **2 members would move up now.** Check the list, then confirm.\n\
             Alex · Member → Elite\n\
             Bob · Member → Elite"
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
    let confirmed = core.handle(panel_press("auto_ranks:confirm", &[], "b7"), now);
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ];
    assert!(confirmed.contains(&Action::Save(Part::RankRules(rules))));
    assert_eq!(
        audits(&confirmed),
        [
            "Rank rules · Members › Automatic ranks\n**Before** · none\n**After** · Member; Elite with 200 days in the guild"
        ]
    );
    // Automatic ranks are off, so nothing runs.
    let later = now + Duration::from_secs(1);
    assert_eq!(sends(core.handle(Event::Tick, later)), []);
}

#[test]
fn a_rank_above_the_start_without_a_condition_shows_and_keeps_save_refused() {
    let rules = vec![
        rule("Officer", Some(1), None, None),
        rule("Member", None, None, None),
        rule("Elite", None, None, None),
    ];
    let (mut core, now, _) = opened((settings(), members(rules)));
    let page = core.handle(panel_press("area:auto_ranks", &[], "b1"), now);
    let shown = text(panel_of(&page));
    assert!(
        shown.ends_with(&format!(
            "**Member** · Start\n\
             **Elite** · needs a condition\n\
             **Officer** · 1 guild experience in 7 days\n\
             {ASKED}"
        )),
        "{shown}"
    );
    let refused = core.handle(panel_press("auto_ranks:save", &[], "b2"), now);
    assert_eq!(
        private_text(&refused),
        "Elite needs a condition. Pick Elite in the menu to set one."
    );
    core.handle(
        panel_press("auto_ranks:conditions:Elite", &["off", "1", "off"], "b3"),
        now,
    );
    assert!(preview(&mut core, now).contains("### Preview"));
}

#[test]
fn conditions_for_a_rank_in_another_case_go_to_its_rule() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, None),
    ];
    let (mut core, now, _) = opened((settings(), members(rules)));
    let changed = core.handle(
        panel_press("auto_ranks:conditions:ELITE", &["off", "1", "off"], "b1"),
        now,
    );
    let shown = text(panel_of(&changed));
    assert!(
        shown.contains("**Member** · Start\n**Elite** · 1 day in the guild\n"),
        "{shown}"
    );
}

#[test]
fn a_rank_without_a_condition_saved_before_the_member_list_keeps_confirm_refused() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(1), None, None),
        rule("Officer", Some(1), None, None),
    ];
    let (mut core, now) = ready_core_with((settings(), members(rules)));
    let opened = core.handle(
        member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    core.handle(
        panel_press("auto_ranks:conditions:Elite", &["off", "off", "off"], "b1"),
        now,
    );
    assert!(preview(&mut core, now).contains("### Preview"));
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, ranked_list(), later);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild()), later);
    let refused = core.handle(panel_press("auto_ranks:confirm", &[], "b2"), later);
    assert_eq!(
        private_text(&refused),
        "Elite needs a condition. Pick Elite in the menu to set one."
    );
}

#[test]
fn a_rank_that_becomes_the_start_drops_its_conditions_on_save() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(50_000), None, None),
        rule("Officer", None, Some(300), None),
    ];
    let (mut core, now, _) = opened((settings(), members(rules)));
    core.handle(panel_press("auto_ranks:choose:Member", &[], "b1"), now);
    let saved = preview(&mut core, now);
    assert!(
        saved.starts_with(
            "## Automatic ranks\n**Automatic ranks**\nOnce a day, moves members up by their \
             days in the guild and their Coleweight place.\n"
        ),
        "{saved}"
    );
    assert!(
        saved.contains("### Preview\n-# Elite is now the start, so its conditions were removed.\n"),
        "{saved}"
    );
    let confirmed = core.handle(panel_press("auto_ranks:confirm", &[], "b3"), now);
    let rules = vec![
        rule("Elite", None, None, None),
        rule("Officer", None, Some(300), None),
    ];
    assert!(
        confirmed.contains(&Action::Save(Part::RankRules(rules))),
        "{confirmed:?}"
    );
}

// Each panel keeps its own draft, so a second admin who opens the page leaves the first one's
// edits alone.
#[test]
fn a_second_panel_on_the_page_leaves_the_first_panels_draft_alone() {
    let (mut core, now, _) = opened((settings(), members(Vec::new())));
    core.handle(panel_press("auto_ranks:choose:Member", &[], "b1"), now);
    core.handle(panel_press("auto_ranks:choose:Elite", &[], "b2"), now);
    core.handle(
        panel_press("auto_ranks:conditions:Elite", &["off", "200", "off"], "b3"),
        now,
    );
    let other_page = text(panel_of(&core.handle(other("open:auto_ranks", "c1"), now)));
    assert!(
        other_page
            .ends_with("Press a rank to add it. Each rank above the start needs a condition."),
        "{other_page}"
    );
    let saved = preview(&mut core, now);
    assert!(
        saved.ends_with("Alex · Member → Elite\nBob · Member → Elite"),
        "{saved}"
    );
    let confirmed = core.handle(panel_press("auto_ranks:confirm", &[], "b4"), now);
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ];
    assert!(
        confirmed.contains(&Action::Save(Part::RankRules(rules))),
        "{confirmed:?}"
    );
}

#[test]
fn confirm_refuses_once_another_panel_changed_the_rules_since_the_draft_started() {
    let (mut core, now, _) = opened((settings(), members(Vec::new())));
    core.handle(other("open:auto_ranks", "c1"), now);
    core.handle(panel_press("auto_ranks:choose:Member", &[], "b1"), now);
    core.handle(panel_press("auto_ranks:choose:Elite", &[], "b2"), now);
    core.handle(
        panel_press("auto_ranks:conditions:Elite", &["off", "200", "off"], "b3"),
        now,
    );
    preview(&mut core, now);
    core.handle(other("auto_ranks:choose:Member", "c2"), now);
    core.handle(other("auto_ranks:choose:Officer", "c3"), now);
    core.handle(
        other_form("auto_ranks:conditions:Officer", &["off", "30", "off"], "c4"),
        now,
    );
    core.handle(other("auto_ranks:save", "c5"), now);
    let theirs = core.handle(other("auto_ranks:confirm", "c6"), now);
    assert!(
        theirs
            .iter()
            .any(|action| matches!(action, Action::Save(Part::RankRules(_)))),
        "{theirs:?}"
    );
    let refused = core.handle(panel_press("auto_ranks:confirm", &[], "b4"), now);
    assert_eq!(
        private_text(&refused),
        "The rules changed since you opened this page. Open it again."
    );
    assert!(
        !refused
            .iter()
            .any(|action| matches!(action, Action::Save(_) | Action::RecordChange(_))),
        "{refused:?}"
    );
}

pub(super) const MOJANG_DAVE: &str = r#"{"id":"da7eda7eda7eda7eda7eda7eda7eda7e","name":"Dave"}"#;

// Dave joined after the guild data, so the directory and the join dates do not know him yet.
pub(super) fn list_with_dave() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Officer --"),
        listed("[VIP] Steve ●  ", &[false]),
        line("                             -- Elite --"),
        listed("[MVP] Carl ●  ", &[false]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  Dave ●  ", &[false, false, false]),
    ])
}
