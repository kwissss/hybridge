use super::joining_page::private_text;
use super::members_page::{BRIDGE_ACCOUNT, HYPIXEL_GUILD, feed, four_members, list_of, listed};
use super::moderation::officer_slash;
use super::panel::{member_press, panel_of, panel_press, text};
use super::player_directory::{MOJANG_BOB, guild_with};
use super::purge::{LONG_AGO, admin_opens, buttons, listed_without_key, review, stay};
use super::*;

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
    let actions = core.handle(panel_press("purge:review", &[], "b1"), later);
    let panel = panel_of(&actions);
    assert_eq!(
        text(panel),
        "## Purge\nKicks members who fail a stay condition, once you check the list. \
         Protected ranks and members with an inactivity notice are never on it. Once a \
         notice runs out or its member ends it, they stay off the list for 3 more days.\n\
         **1 member fails the stay conditions.** Check the list first.\n\
         Alex · Member · seen <t:1690000000:R>"
    );
    assert_eq!(
        buttons(panel),
        [
            ("Kick 1 member", "cfg:900:purge:kick", Style::Danger),
            ("Back", "cfg:900:purge:cancel", Style::Secondary),
        ]
    );
}

#[test]
fn an_empty_list_has_one_back_to_the_purge_page_and_no_reset() {
    let (mut core, later) =
        listed_without_key((stay(Some(3650), None), Kept::default()), four_members());
    let actions = core.handle(panel_press("purge:review", &[], "b1"), later);
    let panel = panel_of(&actions);
    assert!(
        text(panel).contains("\nNo member fails the stay conditions."),
        "{}",
        text(panel)
    );
    assert_eq!(
        buttons(panel),
        [
            ("Show names", "cfg:900:purge:no_data", Style::Secondary),
            ("Back", "cfg:900:purge:cancel", Style::Secondary),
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
    let refused = core.handle(panel_press("purge:review", &[], "b1"), later);
    assert_eq!(private_text(&refused), "Set a stay condition first.");
}

#[test]
fn protected_ranks_members_who_are_away_and_unseen_members_are_not_on_the_list() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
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
                    ..super::player_links::link(8, "Alex")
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
        &core.handle(panel_press("purge:review", &[], "b1"), later),
    ));
    assert!(
        shown.ends_with(
            "**1 member fails the stay conditions.** Check the list first.\n\
             Bob · Member · seen <t:1690000000:R>\n\
             -# 1 member is not on the list yet, because the stay conditions have no data on them."
        ),
        "{shown}"
    );
}

const DAY: u64 = 86_400;

// Alex, whose Discord ID is 8, is not seen for long and has a notice for another day.
fn alex_is_away() -> (Settings, Kept) {
    let (settings, kept) = alex_and_bob();
    (
        settings,
        Kept {
            links: vec![super::player_links::link(8, "Alex")],
            inactivity_notices: vec![InactivityNotice {
                member: NonZeroU64::new(8).unwrap(),
                reason: "vacation".into(),
                until: unix_time(1_700_000_000 + DAY),
            }],
            ..kept
        },
    )
}

fn alex_types(command: &str, arguments: &[&str]) -> Event {
    match super::inactivity::member_slash(command, arguments) {
        Event::SlashCommand(slash) => Event::SlashCommand(SlashCommand {
            user: NonZeroU64::new(8).unwrap(),
            ..slash
        }),
        _ => unreachable!(),
    }
}

fn lists_alex(core: &mut Core, now: Instant) -> bool {
    core.handle(Event::Tick, now);
    admin_opens(core, now);
    let shown = review(core, now);
    let listed = shown.contains("Alex · Member");
    assert!(
        listed || shown.contains("No member fails the stay conditions."),
        "{shown}"
    );
    listed
}

#[test]
fn the_purge_spares_a_member_for_3_days_after_their_notice_ran_out() {
    let (mut core, now) = listed_without_key(alex_is_away(), four_members());
    assert!(!lists_alex(&mut core, now));
    let ended = now + Duration::from_secs(DAY);
    assert!(!lists_alex(&mut core, ended));
    assert!(!lists_alex(
        &mut core,
        ended + Duration::from_secs(3 * DAY - 60)
    ));
    assert!(lists_alex(&mut core, ended + Duration::from_secs(3 * DAY)));
}

#[test]
fn the_purge_spares_a_member_for_3_days_after_they_came_back() {
    let (mut core, now) = listed_without_key(alex_is_away(), four_members());
    core.handle(alex_types("back", &[""]), now);
    assert!(!lists_alex(&mut core, now));
    assert!(!lists_alex(
        &mut core,
        now + Duration::from_secs(3 * DAY - 60)
    ));
    assert!(lists_alex(&mut core, now + Duration::from_secs(3 * DAY)));
}

#[test]
fn the_purge_lists_a_member_at_once_after_an_officer_removed_their_notice() {
    let (mut core, now) = listed_without_key(alex_is_away(), four_members());
    core.handle(officer_slash("back", &["Alex"], "t2"), now);
    assert!(lists_alex(&mut core, now));
}

#[test]
fn the_purge_spares_a_member_whose_notice_an_officer_set() {
    let (settings, kept) = alex_is_away();
    let kept = Kept {
        inactivity_notices: vec![],
        ..kept
    };
    let (mut core, now) = listed_without_key((settings, kept), four_members());
    assert!(lists_alex(&mut core, now));
    let set = officer_slash("inactivity", &["2 weeks", "", "Alex"], "t2");
    core.handle(set, now);
    assert!(!lists_alex(&mut core, now));
}

#[test]
fn the_3_days_after_a_notice_survive_a_restart() {
    let (settings, kept) = alex_is_away();
    let kept = Kept {
        inactivity_notices: vec![],
        inactivity_graces: vec![InactivityGrace {
            member: NonZeroU64::new(8).unwrap(),
            until: unix_time(1_700_000_000 + DAY),
        }],
        ..kept
    };
    let (mut core, now) = listed_without_key((settings, kept), four_members());
    assert!(!lists_alex(&mut core, now));
    assert!(lists_alex(&mut core, now + Duration::from_secs(DAY)));
}

// The earlier notice's 3 days do not come back with the officer's removal of the new notice.
#[test]
fn an_officers_removal_also_ends_the_3_days_of_an_earlier_notice() {
    let (mut core, now) = listed_without_key(alex_is_away(), four_members());
    core.handle(alex_types("back", &[""]), now);
    core.handle(alex_types("inactivity", &["2 weeks", ""]), now);
    core.handle(officer_slash("back", &["Alex"], "t2"), now);
    assert!(lists_alex(&mut core, now));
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
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP] Steve ●  Bob ●  ", &[false, false]),
    ]);
    feed(&mut core, list, later);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), guild), later);
    (core, later)
}

#[test]
fn with_a_key_the_list_holds_the_members_under_the_guild_experience() {
    let (mut core, later) = listed_with_key(stay(None, Some(20_000)));
    assert!(review(&mut core, later).ends_with(
        "**1 member fails the stay conditions.** Check the list first.\n\
             Steve · Member · seen <t:1690000000:R> · 12,345 guild experience in 7 days\n\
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
             Bob · Member · 500 guild experience in 7 days\n\
             Steve · Member · seen <t:1690000000:R> · 12,345 guild experience in 7 days"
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
    assert!(review(&mut core, day_later).contains("Steve · Member"));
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
    let opened = core.handle(member_press(page, &[], &[ADMIN_ROLE], false, "t1"), now);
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
             Alex · Member · seen <t:1690000000:R>"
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
             Alex · Member → Officer"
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
    let refused = core.handle(panel_press("purge:review", &[], "b1"), later);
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

// A purge kicks, so it takes no guild data from before a failed read.
#[test]
fn a_failed_read_after_a_good_one_refuses_the_list() {
    let (mut core, later) = listed_with_key(stay(None, Some(20_000)));
    let hour_later = later + Duration::from_secs(3_601);
    admin_opens(&mut core, hour_later);
    core.handle(
        fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None),
        hour_later,
    );
    let refused = core.handle(panel_press("purge:review", &[], "b1"), hour_later);
    assert_eq!(
        private_text(&refused),
        "The Hypixel API didn't answer, so the guild data is missing. Open the page again."
    );
}

// The bridge account is Staff. Hypixel lets it kick only members below its own rank.
#[test]
fn members_at_or_above_the_bridge_accounts_rank_are_never_on_the_list() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[MVP++] Carl ●  ", &[false]),
        line("                             -- Staff --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  [VIP] Steve ●  ", &[true, false]),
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
             Alex · Member · seen <t:1690000000:R>"
        ),
        "{shown}"
    );
}

// The bridge stopped 14 days before this start. Alex was last seen a day before the stop, and
// Bob 16 days before it.
#[test]
fn the_time_that_the_bridge_was_offline_does_not_count_as_away() {
    const DAY: u64 = 86_400;
    let start = 1_700_000_000;
    let (mut core, later) = listed_without_key(
        (
            stay(Some(10), None),
            Kept {
                downtimes: vec![Downtime {
                    since: unix_time(start - 14 * DAY),
                    until: None,
                    clean_stop: true,
                }],
                ..seen_members(&[
                    (ALEX, "Alex", start - 15 * DAY),
                    (BOB, "Bob", start - 30 * DAY),
                    (STEVE, "Steve", start - 15 * DAY),
                ])
            },
        ),
        four_members(),
    );
    assert_eq!(
        review(&mut core, later),
        "## Purge\nKicks members who fail a stay condition, once you check the list. \
         Protected ranks and members with an inactivity notice are never on it. Once a \
         notice runs out or its member ends it, they stay off the list for 3 more days.\n\
         **1 member fails the stay conditions.** Check the list first.\n\
         Bob · Member · seen <t:1697408000:R>\n\
         -# 1 member is not on the list yet, because Hybridge couldn't see the guild for part of the time since it last saw them."
    );
}
