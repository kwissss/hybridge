use super::auto_links::STEVE;
use super::joining_page::{audit_texts, private_text};
use super::members_page::{
    BRIDGE_ACCOUNT, HYPIXEL_GUILD, MOJANG_BRIDGE_ACCOUNT, edited, feed, four_members, list_of,
    listed,
};
use super::panel::{click, input, panel_of, text};
use super::player_directory::{BOB, MOJANG_BOB, guild_with};
use super::*;

pub(super) fn admin_opens(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(input("open:purge", &[], &[ADMIN_ROLE], false, "t1"), now)
}

pub(super) fn buttons(panel: &Panel) -> Vec<(&str, &str, Style)> {
    panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Buttons(buttons) => Some(buttons),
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
    let purge = ("Purge members", "cfg:900:area:purge", Style::Danger);
    let members = core.handle(
        input("open:members", &[], &[OFFICER_ROLE], false, "t2"),
        now,
    );
    assert!(!buttons(panel_of(&members)).contains(&purge));
    let members = core.handle(input("open:members", &[], &[ADMIN_ROLE], false, "t3"), now);
    assert!(buttons(panel_of(&members)).contains(&purge));
}

#[test]
fn with_a_key_admins_set_each_condition_in_a_form() {
    let (mut core, now) = ready_core();
    let shown = text(panel_of(&admin_opens(&mut core, now)));
    assert!(shown.contains("**Last seen · off**"), "{shown}");
    assert!(shown.contains("**Guild experience · off**"), "{shown}");
    assert!(shown.contains("**New members · off**"), "{shown}");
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
            "last seen condition from off to 30 days",
        ),
        (
            "purge.min_experience",
            "50000",
            "guild experience condition from off to 50,000",
        ),
        (
            "purge.new_member_days",
            "1",
            "new member protection from off to 1 day",
        ),
        (
            "purge.new_member_days",
            "OFF",
            "new member protection from 1 day to off",
        ),
    ];
    for (key, value, change) in changes {
        let actions = core.handle(click(&format!("text:{key}"), &[value], "b3"), now);
        assert_eq!(
            audit_texts(&actions),
            [format!("<@7> changed the {change}.")]
        );
    }
    let shown = text(panel_of(&core.handle(click("area:purge", &[], "b4"), now)));
    assert!(shown.contains("**Last seen · 30 days**"), "{shown}");
    assert!(shown.contains("**Guild experience · 50,000**"), "{shown}");
}

#[test]
fn without_a_key_only_the_last_seen_condition_is_offered() {
    let (mut core, now) = ready_core_with(Settings {
        lookups: false,
        ..settings()
    });
    let shown = text(panel_of(&admin_opens(&mut core, now)));
    assert!(shown.contains("**Last seen · off**"), "{shown}");
    assert!(!shown.contains("**Guild experience"), "{shown}");
    assert!(!shown.contains("**New members"), "{shown}");
    assert!(
        shown.contains("-# Guild experience and new members need a Hypixel API key."),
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
    assert!(page.contains("**Protected ranks · none**"), "{page}");
    let actions = core.handle(click("purge:protect:Officer", &[], "b1"), later);
    assert_eq!(
        audit_texts(&actions),
        ["<@7> changed the protected ranks from none to Officer."]
    );
    let panel = panel_of(&actions);
    assert!(text(panel).contains("**Protected ranks · Officer**"));
    let ranks: Vec<_> = buttons(panel)
        .into_iter()
        .filter(|(_, id, _)| id.contains(":protect:"))
        .collect();
    assert_eq!(
        ranks,
        [
            (
                "Guild Master",
                "cfg:900:purge:protect:Guild Master",
                Style::Secondary
            ),
            ("Officer", "cfg:900:purge:protect:Officer", Style::Success),
            ("Member", "cfg:900:purge:protect:Member", Style::Secondary),
        ]
    );
    let actions = core.handle(click("purge:protect:Officer", &[], "b2"), later);
    assert_eq!(
        audit_texts(&actions),
        ["<@7> changed the protected ranks from Officer to none."]
    );
}

pub(super) const LONG_AGO: u64 = 1_690_000_000;

pub(super) fn seen(uuid: &str, name: &str, at: u64) -> Seen {
    Seen {
        uuid: uuid.into(),
        name: name.into(),
        at: std::time::UNIX_EPOCH + Duration::from_secs(at),
    }
}

pub(super) fn stay(last_seen_days: Option<u32>, min_experience: Option<u32>) -> StayConditions {
    StayConditions {
        last_seen_days,
        min_experience,
        ..StayConditions::default()
    }
}

// The page is open without a key, and the member list came.
pub(super) fn listed_without_key(start: (Settings, Kept), list: Vec<Event>) -> (Core, Instant) {
    let (settings, kept) = start;
    let settings = Settings {
        lookups: false,
        ..settings
    };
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
        Settings {
            stay: stay(Some(30), None),
            ..settings()
        },
        Kept {
            last_seen: vec![
                seen("a1", "Alex", LONG_AGO),
                seen("b2", "Bob", 1_699_900_000),
                seen("c3", "Steve", LONG_AGO),
            ],
            ..Kept::default()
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
        "## 🧹 Purge\nKicks the members who fail a stay condition, after you check the list. \
         Members of protected ranks and members who are away with an inactivity notice are never on it.\n\
         **1 member fails the stay conditions.** Check the list before the kicks.\n\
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
                Settings {
                    stay: stay(None, Some(1_000_000)),
                    ..settings
                },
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
            Settings {
                stay: StayConditions {
                    protected_ranks: vec!["Officer".into()],
                    ..stay(Some(30), None)
                },
                ..settings()
            },
            Kept {
                last_seen: vec![
                    seen("a1", "Alex", LONG_AGO),
                    seen("b2", "Bob", LONG_AGO),
                    seen("c3", "Steve", LONG_AGO),
                ],
                links: vec![Link {
                    uuid: "a1".into(),
                    ..super::auto_links::link(8, "Alex")
                }],
                inactivity_notices: vec![InactivityNotice {
                    member: NonZeroU64::new(8).unwrap(),
                    reason: "vacation".into(),
                    until: std::time::UNIX_EPOCH + Duration::from_secs(1_701_000_000),
                }],
                ..Kept::default()
            },
        ),
        list,
    );
    let shown = text(panel_of(
        &core.handle(click("purge:review", &[], "b1"), later),
    ));
    assert!(
        shown.ends_with(
            "**1 member fails the stay conditions.** Check the list before the kicks.\n\
             **Bob** · Member · seen <t:1690000000:R>\n\
             -# 1 member is not on the list, because no stay condition can judge them yet."
        ),
        "{shown}"
    );
}

// The page is open with a key, and both the guild and the member list came. Steve has
// 12,345 guild experience and joined at 1700000000, and Bob has no last seen time.
fn listed_with_key(stay: StayConditions) -> (Core, Instant) {
    listed_with_guild(stay, HYPIXEL_GUILD)
}

fn listed_with_guild(stay: StayConditions, guild: &str) -> (Core, Instant) {
    let (mut core, now) = ready_core_with((
        Settings { stay, ..settings() },
        Kept {
            last_seen: vec![seen(STEVE, "Steve", LONG_AGO)],
            ..Kept::default()
        },
    ));
    let opened = admin_opens(&mut core, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    let uuid = Fetch::Uuid("kristiaaaaaaaaan".into());
    core.handle(fetched(uuid, MOJANG_BRIDGE_ACCOUNT), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP] Steve ●  Bob ●  ", &[false, false]),
    ]);
    feed(&mut core, list, later);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT.into()), guild), later);
    (core, later)
}

fn review(core: &mut Core, now: Instant) -> String {
    text(panel_of(
        &core.handle(click("purge:review", &[], "b1"), now),
    ))
}

#[test]
fn with_a_key_the_list_holds_the_members_under_the_guild_experience() {
    let (mut core, later) = listed_with_key(stay(None, Some(20_000)));
    assert!(review(&mut core, later).ends_with(
        "**1 member fails the stay conditions.** Check the list before the kicks.\n\
             **Steve** · Member · seen <t:1690000000:R> · 12,345 guild experience in 7 days\n\
             -# 1 member is not on the list, because no stay condition can judge them yet."
    ));
    let (mut core, later) = listed_with_key(stay(None, Some(12_345)));
    assert!(review(&mut core, later).ends_with(
        "No member fails the stay conditions.\n\
             -# 1 member is not on the list, because no stay condition can judge them yet."
    ));
}

#[test]
fn guild_experience_judges_a_member_whom_the_bridge_never_saw() {
    let guild = guild_with(&[(BRIDGE_ACCOUNT, 0), (STEVE, 12_345), (BOB, 500)]);
    let (mut core, later) = listed_with_guild(stay(None, Some(20_000)), &guild);
    core.handle(fetched(Fetch::Name(BOB.into()), MOJANG_BOB), later);
    let shown = review(&mut core, later);
    assert!(
        shown.ends_with(
            "**2 members fail the stay conditions.** Check the list before the kicks.\n\
             **Bob** · Member · 500 guild experience in 7 days\n\
             **Steve** · Member · seen <t:1690000000:R> · 12,345 guild experience in 7 days"
        ),
        "{shown}"
    );
}

#[test]
fn a_member_who_joined_fewer_days_ago_than_the_protection_is_never_on_the_list() {
    let (mut core, later) = listed_with_key(StayConditions {
        new_member_days: Some(1),
        ..stay(Some(30), Some(20_000))
    });
    assert!(review(&mut core, later).contains("No member fails the stay conditions."),);
    // Steve joined at 1700000000, so a day later the protection is over.
    let (mut core, later) = listed_with_key(StayConditions {
        new_member_days: Some(1),
        ..stay(Some(30), Some(20_000))
    });
    let day_later = later + Duration::from_secs(86_400);
    assert!(review(&mut core, day_later).contains("**Steve** · Member"));
}

#[test]
fn with_a_key_the_list_waits_for_the_guild_from_the_api() {
    let (mut core, now) = ready_core_with(Settings {
        stay: stay(None, Some(20_000)),
        ..settings()
    });
    let opened = admin_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, four_members(), later);
    let refused = core.handle(click("purge:review", &[], "b1"), later);
    assert_eq!(
        private_text(&refused),
        "The guild data from the Hypixel API is not read yet. Wait a moment, then try again."
    );
}

// Another opening of the Members page reads the guild again, and the last answer still counts.
#[test]
fn a_new_read_of_the_guild_keeps_the_last_answer() {
    let (mut core, later) = listed_with_key(stay(None, Some(20_000)));
    let hour_later = later + Duration::from_secs(3_601);
    let opened = admin_opens(&mut core, hour_later);
    assert!(opened.contains(&Action::Fetch(Fetch::Guild(BRIDGE_ACCOUNT.into()))));
    assert!(review(&mut core, hour_later).contains("**1 member fails the stay conditions.**"));
}

#[test]
fn the_confirmation_shows_a_long_list_over_pages() {
    let names: Vec<String> = (1..=30).map(|n| format!("Player_{n:02}")).collect();
    let mut rows = vec![line("                             -- Member --")];
    rows.extend(
        names
            .iter()
            .map(|name| listed(&format!("[VIP] {name} ●  "), &[false])),
    );
    let (mut core, later) = listed_without_key(
        (
            Settings {
                stay: stay(Some(30), None),
                ..settings()
            },
            Kept {
                last_seen: names
                    .iter()
                    .map(|name| seen(&name.to_lowercase(), name, LONG_AGO))
                    .collect(),
                ..Kept::default()
            },
        ),
        list_of(rows),
    );
    let actions = core.handle(click("purge:review", &[], "b1"), later);
    let first = text(panel_of(&actions));
    assert!(
        first.contains("**30 members fail the stay conditions.**"),
        "{first}"
    );
    assert!(first.contains("**Player\\_25** · Member"), "{first}");
    assert!(!first.contains("Player\\_26"), "{first}");
    assert!(first.ends_with("-# Page 1 of 2"), "{first}");
    assert_eq!(
        buttons(panel_of(&actions))[..3],
        [
            ("Next", "cfg:900:purge:page:1", Style::Secondary),
            ("Kick 30 members", "cfg:900:purge:kick", Style::Danger),
            ("Cancel", "cfg:900:purge:cancel", Style::Secondary),
        ]
    );
    let second = text(panel_of(
        &core.handle(click("purge:page:1", &[], "b2"), later),
    ));
    assert!(second.contains("**Player\\_26** · Member"), "{second}");
    assert!(!second.contains("Player\\_25"), "{second}");
    assert!(second.ends_with("-# Page 2 of 2"), "{second}");
}
