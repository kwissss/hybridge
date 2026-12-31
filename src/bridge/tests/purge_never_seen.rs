// The purge and the members whom the bridge never saw in the game.

use super::joining_page::private_text;
use super::members_page::{BRIDGE_ACCOUNT, feed, four_members, list_of, listed};
use super::motd::after;
use super::panel::{panel_press, text};
use super::player_directory::guild_with;
use super::player_links::{directory_knows, link};
use super::purge::{LONG_AGO, admin_opens, listed_without_key, review, stay};
use super::purge_gaps::reconnected;
use super::*;

const DAY: u64 = 86_400;

const NOBODY: &str = "No member fails the stay conditions.";
const TWO_WITHOUT_DATA: &str = "No member fails the stay conditions.\n\
    -# 2 members are not on the list yet, because the stay conditions have no data on them.";

// The bridge knows all names, and the first member list comes 8 seconds after the wall clock of the
// settings, with Steve online.
fn starts(settings: Settings) -> (Settings, Kept) {
    let kept = Kept {
        player_names: directory_knows(&["Steve", "Alex", "Bob"]),
        ..Kept::default()
    };
    (settings, kept)
}

fn reviewed(core: &mut Core, now: Instant) -> String {
    core.handle(Event::Tick, now);
    admin_opens(core, now);
    list_in(&review(core, now))
}

fn list_in(shown: &str) -> String {
    let (_, list) = shown.split_once("3 more days.\n").expect("a review");
    list.into()
}

// listed_without_key gives the list 2 seconds before the time that it returns.
fn days_after_the_list(days: u64, now: Instant) -> Instant {
    after(now - Duration::from_secs(2), days * DAY)
}

#[test]
fn a_member_who_was_never_seen_gets_on_the_list_after_the_days_since_the_first_list() {
    let (mut core, now) = listed_without_key(starts(stay(Some(30), None)), four_members());
    let limit = days_after_the_list(30, now);
    assert_eq!(reviewed(&mut core, limit), TWO_WITHOUT_DATA);
    assert_eq!(
        reviewed(&mut core, after(limit, 1)),
        "**2 members fail the stay conditions.** Check the list first.\n\
         Alex · Member · not seen since <t:1700000008:D>\n\
         Bob · Member · not seen since <t:1700000008:D>"
    );
}

#[test]
fn the_purge_kicks_a_member_who_was_never_seen_unless_a_line_shows_them_first() {
    for (events, kicked) in [
        (vec![], true),
        (vec![line("Guild > Alex: hi")], false),
        (vec![line("Guild > Alex joined.")], false),
    ] {
        let (mut core, now) = listed_without_key(starts(stay(Some(30), None)), four_members());
        let late = days_after_the_list(31, now);
        reviewed(&mut core, late);
        feed(&mut core, events, late);
        let mut actions = core.handle(panel_press("purge:kick_count", &["2"], "b2"), late);
        actions.extend(sends_over_time(&mut core, vec![], late));
        let kick = Action::SendInGame(format!("g kick {ALEX} Did not meet the stay conditions"));
        assert_eq!(actions.contains(&kick), kicked, "{actions:?}");
    }
}

#[test]
fn a_protected_rank_and_a_notice_keep_a_member_who_was_never_seen_off_the_list() {
    let until = unix_time(1_700_000_000 + 60 * DAY);
    let (settings, kept) =
        starts(stay(Some(30), None).with_protected_ranks(vec!["Officer".into()]));
    let kept = Kept {
        links: vec![link(8, "Alex")],
        inactivity_notices: vec![InactivityNotice {
            member: NonZeroU64::new(8).unwrap(),
            reason: "vacation".into(),
            until,
        }],
        ..kept
    };
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Officer --"),
        listed("[VIP] Steve ●  ", &[false]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  ", &[false, false]),
    ]);
    let (mut core, now) = listed_without_key((settings, kept), list);
    assert_eq!(
        reviewed(&mut core, days_after_the_list(31, now)),
        "**1 member fails the stay conditions.** Check the list first.\n\
         Bob · Member · not seen since <t:1700000008:D>"
    );
}

// The page is open with a key. The member list came 8 seconds after the wall clock of the settings,
// and the guild data of these members comes now.
fn with_key(settings: Settings, experience: &[(PlayerUuid, u64)], days: u64) -> String {
    let (mut core, now) = ready_core_with(starts(settings));
    let opened = admin_opens(&mut core, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = after(now, 6);
    feed(&mut core, four_members(), later);
    let members = [&[(BRIDGE_ACCOUNT, 0), (STEVE, 90_000)], experience].concat();
    let guild = guild_with(&members);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild), later);
    let end = after(later, days * DAY + 1);
    core.handle(Event::Tick, end);
    admin_opens(&mut core, end);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild), end);
    list_in(&review(&mut core, end))
}

#[test]
fn enough_guild_experience_does_not_keep_a_member_who_was_never_seen_off_the_list() {
    let both = || stay(Some(30), Some(20_000));
    let enough = [(ALEX, 90_000), (BOB, 500)];
    assert_eq!(
        with_key(both(), &enough, 29),
        "**1 member fails the stay conditions.** Check the list first.\n\
         Bob · Member · 500 guild experience in 7 days",
        "before the days"
    );
    assert_eq!(
        with_key(both(), &enough, 30),
        "**2 members fail the stay conditions.** Check the list first.\n\
         Alex · Member · not seen since <t:1700000008:D> · 90,000 guild experience in 7 days\n\
         Bob · Member · not seen since <t:1700000008:D> · 500 guild experience in 7 days",
        "after the days"
    );
    assert_eq!(
        with_key(stay(None, Some(20_000)), &enough, 30),
        "**1 member fails the stay conditions.** Check the list first.\n\
         Bob · Member · 500 guild experience in 7 days",
        "without the last seen condition"
    );
}

// The members joined at 1680000000, which is 231 days before the start.
#[test]
fn the_new_member_condition_keeps_a_member_who_was_never_seen_off_the_list() {
    for (new_member_days, expected) in [
        (400, TWO_WITHOUT_DATA),
        (
            200,
            "**2 members fail the stay conditions.** Check the list first.\n\
             Alex · Member · not seen since <t:1700000008:D>\n\
             Bob · Member · not seen since <t:1700000008:D>",
        ),
    ] {
        let settings = stay(Some(30), None).with_new_member_days(Some(new_member_days));
        let shown = with_key(settings, &[(ALEX, 0), (BOB, 0)], 31);
        assert_eq!(shown, expected, "{new_member_days} days");
    }
}

// Alex is 40 days on the list at the start, and the bridge was off for 20 of them. Everybody with
// a last seen time was seen after that.
fn first_listed_before_a_downtime() -> (Settings, Kept) {
    let start = 1_700_000_000;
    let kept = Kept {
        first_listed: vec![FirstListed {
            uuid: ALEX,
            at: unix_time(start - 40 * DAY),
        }],
        downtimes: vec![Downtime {
            since: unix_time(start - 30 * DAY),
            until: Some(unix_time(start - 10 * DAY)),
            clean_stop: true,
        }],
        kept_guild: Some(KeptGuild {
            name: "Quiet Harbor Lanterns".into(),
            members: vec![(STEVE, None), (ALEX, None), (BOB, None)],
            question: None,
        }),
        ..seen_members(&[
            (STEVE, "Steve", start - DAY),
            (ALEX, "Alex", start - DAY),
            (BOB, "Bob", start - DAY),
        ])
    };
    let last_seen = (kept.last_seen.iter())
        .filter(|seen| seen.uuid != ALEX)
        .cloned()
        .collect();
    (stay(Some(30), None), Kept { last_seen, ..kept })
}

#[test]
fn a_downtime_after_the_first_list_does_not_count_after_a_restart_and_a_reconnect() {
    let waits = "No member fails the stay conditions.\n\
        -# 1 member is not on the list yet, because the stay conditions have no data on them.";
    let alex = "Alex · Member · not seen since <t:1696544000:D>";
    let (mut core, now) = listed_without_key(first_listed_before_a_downtime(), four_members());
    assert_eq!(reviewed(&mut core, now), waits, "after the start");
    core.handle(Event::Disconnected(Side::Minecraft), after(now, 60));
    let back = reconnected(&mut core, after(now, 120));
    assert_eq!(reviewed(&mut core, back), waits, "after a reconnect");
    let late = reviewed(&mut core, after(now, 11 * DAY));
    assert!(late.contains(alex), "{late}");
}

fn names(core: &mut Core, now: Instant) -> String {
    private_text(&core.handle(panel_press("purge:no_data", &[], "b2"), now))
}

// Notch has no answer from Mojang, and the guild has no player named Jeb.
#[test]
fn a_button_names_the_members_without_data() {
    let list = |online| {
        list_of(vec![
            line("                             -- Guild Master --"),
            listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
            line("                             -- Member --"),
            listed("_Foo_ ●  Alex ●  Steve ●  ", &[false, false, online]),
            listed("Notch ●  Jeb ●  ", &[false, false]),
        ])
    };
    for steve_is_listed in [true, false] {
        let (settings, mut kept) = starts(stay(Some(30), None));
        kept.player_names = directory_knows(&["Steve", "Alex", "_Foo_"]);
        if steve_is_listed {
            kept.last_seen = seen_members(&[(STEVE, "Steve", LONG_AGO)]).last_seen;
        }
        let (mut core, now) = listed_without_key((settings, kept), list(!steve_is_listed));
        core.handle(no_player("jeb"), now);
        let shown = reviewed(&mut core, now);
        assert_eq!(shown.starts_with(NOBODY), !steve_is_listed, "{shown}");
        assert!(
            shown.ends_with(
                "-# 4 members are not on the list yet, because the stay conditions have no data on them."
            ),
            "{shown}"
        );
        let expected = "**Not seen online yet**\n\
            \\_Foo\\_, Alex\n\
            **No player found with this name**\n\
            Jeb, Notch";
        assert_eq!(names(&mut core, now), expected);
        // The names are those of the review, as the count is.
        core.handle(line("Guild > Alex joined."), now);
        core.handle(super::player_links::mojang("Notch"), now);
        assert_eq!(names(&mut core, now), expected);
    }
}

#[test]
fn a_group_without_names_and_a_review_without_a_count_show_nothing() {
    let (mut core, now) = listed_without_key(starts(stay(Some(30), None)), four_members());
    reviewed(&mut core, now);
    assert_eq!(names(&mut core, now), "**Not seen online yet**\nAlex, Bob");
    let (settings, _) = starts(stay(Some(30), None));
    let recent = 1_699_990_000;
    let kept = seen_members(&[
        (STEVE, "Steve", recent),
        (ALEX, "Alex", recent),
        (BOB, "Bob", recent),
    ]);
    let (mut core, now) = listed_without_key((settings, kept), four_members());
    core.handle(Event::Tick, now);
    admin_opens(&mut core, now);
    let actions = core.handle(panel_press("purge:review", &[], "b1"), now);
    let panel = super::panel::panel_of(&actions);
    assert!(text(panel).ends_with(NOBODY));
    assert!(!super::panel::labels(panel).contains(&"Show names"));
}

// Guild data from before the join of a member lacks them.
#[test]
fn a_seen_member_whom_only_guild_experience_could_judge_has_a_group_of_their_own() {
    let settings = stay(None, Some(20_000));
    let (mut core, now) = ready_core_with(starts(settings));
    let opened = admin_opens(&mut core, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = after(now, 6);
    feed(&mut core, four_members(), later);
    let guild = guild_with(&[(BRIDGE_ACCOUNT, 0), (BOB, 90_000)]);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild), later);
    review(&mut core, later);
    assert_eq!(
        names(&mut core, later),
        "**Not seen online yet**\n\
         Alex\n\
         **No guild experience read yet**\n\
         Steve"
    );
}

// Each name has 16 characters, two of which show escaped.
#[test]
fn more_names_than_fit_end_in_a_count() {
    let long: Vec<String> = (1000..1240).map(|n| format!("_long_name_{n}_")).collect();
    let mut rows = vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
    ];
    rows.extend(
        long.iter()
            .map(|name| listed(&format!("{name} ●  "), &[false])),
    );
    let known: Vec<&str> = long.iter().map(String::as_str).collect();
    let (settings, _) = starts(stay(Some(30), None));
    let kept = Kept {
        player_names: directory_knows(&known),
        ..Kept::default()
    };
    let (mut core, now) = listed_without_key((settings, kept), list_of(rows));
    reviewed(&mut core, now);
    let shown = names(&mut core, now);
    let (listed, rest) = shown.rsplit_once("\nand ").unwrap();
    let count = listed.matches("long").count();
    assert!((100..240).contains(&count), "{count}");
    assert_eq!(rest, format!("{} more.", 240 - count));
    assert!(shown.len() <= 4_000, "{}", shown.len());
}
