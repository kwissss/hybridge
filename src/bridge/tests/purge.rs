use super::joining_page::private_text;
use super::members_page::{
    BRIDGE_ACCOUNT, HYPIXEL_GUILD, edited, feed, four_members, list_of, listed,
};
use super::panel::{click, input, linked_pages, panel_of, text, values};
use super::player_directory::{MOJANG_BOB, guild_with};
use super::setting_entries::audits;
use super::*;

pub(super) fn admin_opens(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(input("open:purge", &[], &[ADMIN_ROLE], false, "t1"), now)
}

pub(super) fn buttons(panel: &Panel) -> Vec<(&str, &str, Style)> {
    panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Buttons(buttons) => Some(buttons.iter().collect()),
            Block::Section { button, .. } => Some(vec![button]),
            _ => None,
        })
        .flatten()
        .map(|button| (button.label.as_str(), button.id.as_str(), button.style))
        .collect()
}

#[test]
fn officers_can_neither_open_the_purge_nor_press_its_buttons() {
    let (mut core, now) = ready_core();
    let opened = core.handle(input("open:purge", &[], &[OFFICER_ROLE], false, "t1"), now);
    assert_eq!(private_text(&opened), "Only admins can change settings.");
    admin_opens(&mut core, now);
    let pressed = core.handle(
        input("cfg:900:purge:review", &[], &[OFFICER_ROLE], false, "b1"),
        now,
    );
    assert_eq!(private_text(&pressed), "Only admins can change settings.");
    let mut topic = |roles: &[u64], token: &str| {
        let opened = core.handle(input("open:members_topic", &[], roles, false, token), now);
        linked_pages(panel_of(&opened))
    };
    assert!(!topic(&[OFFICER_ROLE], "t2").contains(&"purge".into()));
    assert!(topic(&[ADMIN_ROLE], "t3").contains(&"purge".into()));
}

#[test]
fn with_a_key_admins_set_each_condition_in_a_form() {
    let (mut core, now) = ready_core();
    assert_eq!(
        values(panel_of(&admin_opens(&mut core, now)))[..3],
        [
            ("Last seen within", "Off"),
            ("Guild experience in 7 days", "Off"),
            ("New members safe for", "Off"),
        ]
    );
    let form = core.handle(click("form:purge.min_experience", &[], "b1"), now);
    assert_eq!(
        form,
        [Action::PanelRespond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b1".into(),
            },
            response: PanelResponse::Form {
                id: "cfg:900:text:purge.min_experience".into(),
                title: "Guild experience condition".into(),
                fields: vec![FormField {
                    label: "Least guild experience in 7 days, or off".into(),
                    value: "off".into(),
                    long: false,
                    max_length: 10,
                    required: true,
                }],
            },
        }]
    );
    let refused = core.handle(click("text:purge.last_seen_days", &["0"], "b2"), now);
    assert_eq!(
        private_text(&refused),
        "Write a whole number above 0, such as 30, or off."
    );
    let changes = [
        (
            "purge.last_seen_days",
            "30",
            "Last seen condition · Members › Purge\n**Before:** off\n**After:** 30 days",
        ),
        (
            "purge.min_experience",
            "50000",
            "Guild experience condition · Members › Purge\n**Before:** off\n**After:** 50,000",
        ),
        (
            "purge.new_member_days",
            "1",
            "New member protection · Members › Purge\n**Before:** off\n**After:** 1 day",
        ),
        (
            "purge.new_member_days",
            "OFF",
            "New member protection · Members › Purge\n**Before:** 1 day\n**After:** off",
        ),
    ];
    for (key, value, change) in changes {
        let actions = core.handle(click(&format!("text:{key}"), &[value], "b3"), now);
        assert_eq!(audits(&actions), [change]);
    }
    let page = core.handle(click("area:purge", &[], "b4"), now);
    assert_eq!(
        values(panel_of(&page))[..2],
        [
            ("Last seen within", "30 days"),
            ("Guild experience in 7 days", "50,000"),
        ]
    );
}

#[test]
fn without_a_key_only_the_last_seen_condition_is_offered() {
    let (mut core, now) = ready_core_with(settings().with_lookups(false));
    let opened = admin_opens(&mut core, now);
    let shown = text(panel_of(&opened));
    assert_eq!(
        values(panel_of(&opened)),
        [
            ("Last seen within", "Off"),
            ("Find members to purge", "Find")
        ]
    );
    assert!(
        shown.contains("-# The other stay conditions need a Hypixel API key."),
        "{shown}"
    );
}

#[test]
fn admins_protect_a_rank_with_its_button() {
    let (mut core, now) = ready_core();
    let opened = admin_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let page = edited(&feed(&mut core, four_members(), later));
    assert!(page.contains("**Protected ranks**"), "{page}");
    let actions = core.handle(click("purge:protect:Officer", &[], "b1"), later);
    assert_eq!(
        audits(&actions),
        ["Protected ranks · Members › Purge\n**Before:** none\n**After:** Officer"]
    );
    let panel = panel_of(&actions);
    let ranks: Vec<_> = buttons(panel)
        .into_iter()
        .filter(|(_, id, _)| id.contains(":protect:"))
        .collect();
    assert_eq!(
        ranks,
        [
            ("Officer", "cfg:900:purge:protect:Officer", Style::Success),
            ("Member", "cfg:900:purge:protect:Member", Style::Secondary),
        ]
    );
    let actions = core.handle(click("purge:protect:Officer", &[], "b2"), later);
    assert_eq!(
        audits(&actions),
        ["Protected ranks · Members › Purge\n**Before:** Officer\n**After:** none"]
    );
}

pub(super) const LONG_AGO: u64 = 1_690_000_000;

pub(super) fn stay(last_seen_days: Option<u32>, min_experience: Option<u32>) -> Settings {
    settings()
        .with_last_seen_days(last_seen_days)
        .with_min_experience(min_experience)
}

// The page is open without a key, and the member list came.
pub(super) fn listed_without_key(start: (Settings, Kept), list: Vec<Event>) -> (Core, Instant) {
    let (settings, kept) = start;
    let settings = settings.with_lookups(false);
    let (mut core, now) = ready_core_with((settings, kept));
    let opened = admin_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, list, later);
    (core, later)
}

// Alex was last seen long ago and Bob a day ago. Steve is online.
fn alex_and_bob() -> (Settings, Kept) {
    (
        stay(Some(30), None),
        Kept {
            ..seen_members(&[
                (ALEX, "Alex", LONG_AGO),
                (BOB, "Bob", 1_699_900_000),
                (STEVE, "Steve", LONG_AGO),
            ])
        },
    )
}

#[test]
fn without_a_key_the_list_holds_the_members_not_seen_for_longer_than_the_condition() {
    let (mut core, later) = listed_without_key(alex_and_bob(), four_members());
    let actions = core.handle(click("purge:review", &[], "b1"), later);
    let panel = panel_of(&actions);
    assert_eq!(
        text(panel),
        "## Purge\nKicks members who fail a stay condition, once you check the list. \
         Protected ranks and members with an inactivity notice are never on it.\n\
         **1 member fails the stay conditions.** Check the list first.\n\
         **Alex** · Member · seen <t:1690000000:R>"
    );
    assert_eq!(
        buttons(panel)[..2],
        [
            ("Kick 1 member", "cfg:900:purge:kick", Style::Danger),
            ("Cancel", "cfg:900:purge:cancel", Style::Secondary),
        ]
    );
}

#[test]
fn without_a_key_the_guild_experience_condition_does_not_apply() {
    let (mut core, later) = listed_without_key(
        {
            let (settings, kept) = alex_and_bob();
            (
                settings
                    .with_last_seen_days(None)
                    .with_min_experience(Some(1_000_000)),
                kept,
            )
        },
        four_members(),
    );
    let refused = core.handle(click("purge:review", &[], "b1"), later);
    assert_eq!(private_text(&refused), "Set a stay condition first.");
}

#[test]
fn protected_ranks_members_who_are_away_and_unseen_members_are_not_on_the_list() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        line("                             -- Officer --"),
        listed("[VIP] Steve ●  ", &[false]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  Carl ●  ", &[false, false, false]),
    ]);
    let (mut core, later) = listed_without_key(
        (
            stay(Some(30), None).with_protected_ranks(vec!["Officer".into()]),
            Kept {
                links: vec![Link {
                    uuid: ALEX,
                    ..super::auto_links::link(8, "Alex")
                }],
                inactivity_notices: vec![InactivityNotice {
                    member: NonZeroU64::new(8).unwrap(),
                    reason: "vacation".into(),
                    until: std::time::UNIX_EPOCH + Duration::from_secs(1_701_000_000),
                }],
                ..seen_members(&[
                    (ALEX, "Alex", LONG_AGO),
                    (BOB, "Bob", LONG_AGO),
                    (STEVE, "Steve", LONG_AGO),
                ])
            },
        ),
        list,
    );
    let shown = text(panel_of(
        &core.handle(click("purge:review", &[], "b1"), later),
    ));
    assert!(
        shown.ends_with(
            "**1 member fails the stay conditions.** Check the list first.\n\
             **Bob** · Member · seen <t:1690000000:R>\n\
             -# 1 member is not on the list yet, because the stay conditions have no data on them."
        ),
        "{shown}"
    );
}

// The page is open with a key, and both the guild and the member list came. Steve has
// 12,345 guild experience and joined at 1700000000, and Bob has no last seen time.
fn listed_with_key(stay: Settings) -> (Core, Instant) {
    listed_with_guild(stay, HYPIXEL_GUILD)
}

fn listed_with_guild(stay: Settings, guild: &str) -> (Core, Instant) {
    let (mut core, now) = ready_core_with((
        stay,
        Kept {
            ..seen_members(&[(STEVE, "Steve", LONG_AGO)])
        },
    ));
    let opened = admin_opens(&mut core, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP] Steve ●  Bob ●  ", &[false, false]),
    ]);
    feed(&mut core, list, later);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), guild), later);
    (core, later)
}

pub(super) fn review(core: &mut Core, now: Instant) -> String {
    text(panel_of(
        &core.handle(click("purge:review", &[], "b1"), now),
    ))
}

#[test]
fn with_a_key_the_list_holds_the_members_under_the_guild_experience() {
    let (mut core, later) = listed_with_key(stay(None, Some(20_000)));
    assert!(review(&mut core, later).ends_with(
        "**1 member fails the stay conditions.** Check the list first.\n\
             **Steve** · Member · seen <t:1690000000:R> · 12,345 guild experience in 7 days\n\
             -# 1 member is not on the list yet, because the stay conditions have no data on them."
    ));
    let (mut core, later) = listed_with_key(stay(None, Some(12_345)));
    assert!(review(&mut core, later).ends_with(
        "No member fails the stay conditions.\n\
             -# 1 member is not on the list yet, because the stay conditions have no data on them."
    ));
}

#[test]
fn guild_experience_judges_a_member_whom_the_bridge_never_saw() {
    let guild = guild_with(&[(BRIDGE_ACCOUNT, 0), (STEVE, 12_345), (BOB, 500)]);
    let (mut core, later) = listed_with_guild(stay(None, Some(20_000)), &guild);
    core.handle(fetched(Fetch::NameOfUuid(BOB), MOJANG_BOB), later);
    let shown = review(&mut core, later);
    assert!(
        shown.ends_with(
            "**2 members fail the stay conditions.** Check the list first.\n\
             **Bob** · Member · 500 guild experience in 7 days\n\
             **Steve** · Member · seen <t:1690000000:R> · 12,345 guild experience in 7 days"
        ),
        "{shown}"
    );
}

#[test]
fn a_member_who_joined_fewer_days_ago_than_the_protection_is_never_on_the_list() {
    let (mut core, later) =
        listed_with_key(stay(Some(30), Some(20_000)).with_new_member_days(Some(1)));
    assert!(review(&mut core, later).contains("No member fails the stay conditions."),);
    // Steve joined at 1700000000, so a day later the protection is over.
    let (mut core, later) =
        listed_with_key(stay(Some(30), Some(20_000)).with_new_member_days(Some(1)));
    let day_later = later + Duration::from_secs(86_400);
    assert!(review(&mut core, day_later).contains("**Steve** · Member"));
}

// The page is open, and the member list and a guild without Alex came. The bridge keeps Alex's
// join date, 231 days before the tests' wall clock, from before.
fn opened_without_alex_in_the_guild(page: &str, start: (Settings, Kept)) -> (Core, Instant) {
    let (settings, kept) = start;
    let kept = Kept {
        join_dates: vec![JoinDate {
            uuid: ALEX,
            joined: unix_time(1_680_000_000),
            celebrated: None,
        }],
        ..kept
    };
    let (mut core, now) = ready_core_with((settings, kept));
    let opened = core.handle(input(page, &[], &[ADMIN_ROLE], false, "t1"), now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, four_members(), later);
    let guild = guild_with(&[(BRIDGE_ACCOUNT, 0), (STEVE, 12_345)]);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild), later);
    (core, later)
}

#[test]
fn purge_and_automatic_ranks_count_days_in_the_guild_from_the_same_join_date() {
    let seen = || seen_members(&[(ALEX, "Alex", LONG_AGO), (STEVE, "Steve", LONG_AGO)]);
    let protected = stay(Some(30), None).with_new_member_days(Some(200));
    let (mut core, later) = opened_without_alex_in_the_guild("open:purge", (protected, seen()));
    let shown = review(&mut core, later);
    assert!(
        shown.contains(
            "**1 member fails the stay conditions.** Check the list first.\n\
             **Alex** · Member · seen <t:1690000000:R>"
        ),
        "{shown}"
    );
    let rules = vec![
        super::auto_ranks::rule("Member", None, None, None),
        super::auto_ranks::rule("Officer", None, Some(200), None),
    ];
    let kept = Kept {
        rank_rules: rules,
        ..seen()
    };
    let (mut core, later) = opened_without_alex_in_the_guild("open:auto_ranks", (settings(), kept));
    let shown = super::auto_ranks::preview(&mut core, later);
    assert!(
        shown.contains(
            "**1 member would move up now.** Check the list, then confirm.\n\
             **Alex** · Member → Officer"
        ),
        "{shown}"
    );
}

#[test]
fn with_a_key_the_list_waits_for_the_guild_from_the_api() {
    let (mut core, now) = ready_core_with(stay(None, Some(20_000)));
    let opened = admin_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, four_members(), later);
    let refused = core.handle(click("purge:review", &[], "b1"), later);
    assert_eq!(
        private_text(&refused),
        "Still reading the guild data from the Hypixel API. Try again in a moment."
    );
}

// Another opening of the Members page reads the guild again, and the last answer still counts.
#[test]
fn a_new_read_of_the_guild_keeps_the_last_answer() {
    let (mut core, later) = listed_with_key(stay(None, Some(20_000)));
    let hour_later = later + Duration::from_secs(3_601);
    let opened = admin_opens(&mut core, hour_later);
    assert!(opened.contains(&Action::Fetch(Fetch::Guild(BRIDGE_ACCOUNT))));
    assert!(review(&mut core, hour_later).contains("**1 member fails the stay conditions.**"));
}

// The bridge account is Staff. Hypixel lets it kick only members below its own rank.
#[test]
fn members_at_or_above_the_bridge_accounts_rank_are_never_on_the_list() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[MVP++] Carl ●  ", &[false]),
        line("                             -- Staff --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  [VIP] Steve ●  ", &[true, false]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  ", &[false]),
    ]);
    let (mut core, later) = listed_without_key(
        (
            stay(Some(30), None),
            seen_members(&[
                (CARL, "Carl", LONG_AGO),
                (STEVE, "Steve", LONG_AGO),
                (ALEX, "Alex", LONG_AGO),
            ]),
        ),
        list,
    );
    let shown = review(&mut core, later);
    assert!(
        shown.ends_with(
            "**1 member fails the stay conditions.** Check the list first.\n\
             **Alex** · Member · seen <t:1690000000:R>"
        ),
        "{shown}"
    );
}
