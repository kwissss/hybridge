use super::joining_page::private_text;
use super::members_page::{BRIDGE_ACCOUNT, edited, feed, fetches, list_of, listed};
use super::panel::{click, input, linked_pages, panel_of, text};
use super::player_directory::guild_with;
use super::purge::{LONG_AGO, buttons};
use super::setting_entries::audits;
use super::*;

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
    }
}

// The page is open, and the member list and the guild came. The actions are those of the list.
fn opened(start: (Settings, Kept)) -> (Core, Instant, Vec<Action>) {
    opened_with(start, ranked_list())
}

pub(super) fn opened_with(
    start: (Settings, Kept),
    list: Vec<Event>,
) -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = ready_core_with(start);
    let opened = core.handle(
        input("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let listed = feed(&mut core, list, later);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild()), later);
    (core, later, listed)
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

pub(super) fn preview(core: &mut Core, now: Instant) -> String {
    text(panel_of(
        &core.handle(click("auto_ranks:save", &[], "b9"), now),
    ))
}

#[test]
fn admins_reach_the_page_from_the_members_topic_and_officers_cannot_open_it() {
    let (mut core, now) = ready_core();
    let topic = core.handle(
        input("open:members_topic", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    assert!(linked_pages(panel_of(&topic)).contains(&"auto_ranks".into()));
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
            "### Ladder\nPress a rank to add it. Each rank above the start needs a condition.\n\
             **Member** · Start\n\
             **Elite** · 50,000 guild experience in 7 days\n\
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
    let saved = core.handle(click("auto_ranks:save", &[], "b6"), now);
    let panel = panel_of(&saved);
    assert!(
        text(panel).ends_with(
            "### Preview\n\
             **1 member would move up now.** Check the list, then confirm.\n\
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
        audits(&confirmed),
        [
            "Rank rules · Members › Automatic ranks\n**Before:** none\n**After:** Member; Elite with 50,000 guild experience in 7 days"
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
    let page = core.handle(click("area:auto_ranks", &[], "b1"), now);
    let shown = text(panel_of(&page));
    assert!(
        shown.ends_with(
            "**Member** · Start\n\
             **Elite** · needs a condition\n\
             **Officer** · 1 guild experience in 7 days"
        ),
        "{shown}"
    );
    let refused = core.handle(click("auto_ranks:save", &[], "b2"), now);
    assert_eq!(
        private_text(&refused),
        "Elite needs a condition. Pick Elite in the menu to set one."
    );
    core.handle(
        click("auto_ranks:conditions:Elite", &["off", "1", "off"], "b3"),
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
        click("auto_ranks:conditions:ELITE", &["off", "1", "off"], "b1"),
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
        input("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    core.handle(
        click("auto_ranks:conditions:Elite", &["off", "off", "off"], "b1"),
        now,
    );
    assert!(preview(&mut core, now).contains("### Preview"));
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, ranked_list(), later);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild()), later);
    let refused = core.handle(click("auto_ranks:confirm", &[], "b2"), later);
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
    core.handle(click("auto_ranks:choose:Member", &[], "b1"), now);
    let saved = preview(&mut core, now);
    assert!(
        saved.starts_with(
            "## Automatic ranks\n**Automatic ranks**\nOnce a day, moves members up to the highest \
             rank whose conditions they meet.\n"
        ),
        "{saved}"
    );
    assert!(
        saved.contains("### Preview\n-# Elite is now the start, so its conditions were removed.\n"),
        "{saved}"
    );
    let confirmed = core.handle(click("auto_ranks:confirm", &[], "b3"), now);
    let rules = vec![
        rule("Elite", None, None, None),
        rule("Officer", None, Some(300), None),
    ];
    assert!(
        confirmed.contains(&Action::Save(Part::RankRules(rules))),
        "{confirmed:?}"
    );
}

#[test]
fn only_members_of_chosen_ranks_move_and_only_up() {
    // Elite alone is the start, and Steve is an Officer, a rank off the ladder.
    let rules = vec![rule("Elite", None, None, None)];
    let (mut core, now, _) = opened((settings(), members(rules)));
    assert!(preview(&mut core, now).ends_with("**Nobody would move up now.**"));
    core.handle(click("auto_ranks:cancel", &[], "b1"), now);
    core.handle(click("auto_ranks:choose:Member", &[], "b2"), now);
    core.handle(
        click("auto_ranks:conditions:Elite", &["5000", "200", "off"], "b3"),
        now,
    );
    assert!(preview(&mut core, now).ends_with(
        "**2 members would move up now.** Check the list, then confirm.\n\
         **Alex** · Member → Elite\n\
         **Bob** · Member → Elite"
    ));
    core.handle(click("auto_ranks:cancel", &[], "b4"), now);
    core.handle(
        click("auto_ranks:conditions:Elite", &["5000", "232", "off"], "b5"),
        now,
    );
    assert!(preview(&mut core, now).ends_with("**Nobody would move up now.**"));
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
    assert_eq!(asked, [&Fetch::Profiles(ALEX), &Fetch::Profiles(BOB)]);
    // Confirm records only a change.
    core.handle(
        click("auto_ranks:conditions:Elite", &["off", "off", "150"], "b0"),
        now,
    );
    let shown = preview(&mut core, now);
    assert!(
        shown.ends_with(
            "**Nobody would move up now.**\n\
             -# SkyBlock levels known for 0 of 2. The list fills in as they come."
        ),
        "{shown}"
    );
    let refused = core.handle(click("auto_ranks:confirm", &[], "b1"), now);
    assert_eq!(
        private_text(&refused),
        "The preview isn't done yet. Confirm once it shows every member."
    );
    // The guild data edited the page, and each level comes after the 2 seconds between edits.
    let alex = core.handle(
        fetched(Fetch::Profiles(ALEX), &profile(ALEX, 23_456)),
        now + Duration::from_secs(2),
    );
    assert!(edited(&alex).ends_with(
        "**Alex** · Member → Elite\n\
         -# SkyBlock levels known for 1 of 2. The list fills in as they come."
    ));
    // Bob has no SkyBlock profile, so his level is 0.
    let bob = core.handle(
        fetched(Fetch::Profiles(BOB), r#"{"success":true,"profiles":null}"#),
        now + Duration::from_secs(4),
    );
    assert!(edited(&bob).ends_with("**Alex** · Member → Elite"));
    let confirmed = core.handle(
        click("auto_ranks:confirm", &[], "b2"),
        now + Duration::from_secs(4),
    );
    assert_eq!(audits(&confirmed).len(), 1);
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
    // Confirm records only a change.
    core.handle(
        click("auto_ranks:conditions:Elite", &["off", "100", "off"], "b0"),
        now,
    );
    let saved = core.handle(click("auto_ranks:save", &[], "b1"), now);
    let panel = panel_of(&saved);
    assert!(
        text(panel).ends_with(
            "**Alex** · Member → Elite\n\
             **Bob** · Member → Elite\n\
             -# Still looking up 1 member, so they're not on the list yet."
        ),
        "{}",
        text(panel)
    );
    assert!(
        !buttons(panel)
            .iter()
            .any(|(label, _, _)| *label == "Confirm")
    );
    // The guild data edited the page, and the next edit can come 2 seconds later.
    let found = core.handle(
        fetched(Fetch::UuidOfName("dave".into()), MOJANG_DAVE),
        now + Duration::from_secs(2),
    );
    let shown = edited(&found);
    assert!(
        shown.ends_with(
            "**Bob** · Member → Elite\n\
             -# 1 member has no join date yet, so days in the guild can't count for them."
        ),
        "{shown}"
    );
    let confirmed = core.handle(
        click("auto_ranks:confirm", &[], "b2"),
        now + Duration::from_secs(2),
    );
    assert_eq!(audits(&confirmed).len(), 1);
}
