use super::auto_rank_runs::logged_in;
use super::member_card::{facts, picks};
use super::members_page::{
    BRIDGE_ACCOUNT, HYPIXEL_GUILD, edited, feed, fetches, officer_opens, officer_presses,
    opened_with_key, steve_offline,
};
use super::panel::{member_press, panel_of, text};
use super::*;

// Hypixel's answer about Notch, who is in no guild.
const HYPIXEL_NO_GUILD: &str = include_str!("fixtures/hypixel_no_guild.json");

// The guild data gives the join date, and the member card shows the guild experience.
#[test]
fn a_row_shows_the_join_date_without_the_guild_experience() {
    let (mut core, later) = opened_with_key();
    // The member list edited the page, and the next edit can come 2 seconds later.
    let answer = core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD),
        later + Duration::from_secs(2),
    );
    assert_eq!(
        edited(&answer),
        "## Member list\n**Sort by**\n3 members · 1 online now\n\
         **Guild Master**\n\
         🟢 TIDEWATERRRRRRRR · joined <t:1690000000:D>\n\
         **Member**\n\
         ⚫ Bob\n\
         ⚫ Steve · seen <t:1690000000:R> · joined <t:1700000000:D>"
    );
}

#[test]
fn the_member_card_shows_the_guild_experience_once_the_guild_data_is_there() {
    let (mut core, later) = opened_with_key();
    let card = |core: &mut Core, uuid: PlayerUuid| {
        let panel = super::member_card::card_picked(core, uuid.as_str(), &[OFFICER_ROLE], later);
        super::panel::text(&panel)
    };
    let before = card(&mut core, STEVE);
    assert!(!before.contains("guild experience"), "{before}");
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later);
    let shown = card(&mut core, STEVE);
    assert!(
        shown.starts_with(
            "## Steve\nRank **Member**\n⚫ Seen <t:1690000000:R>\n12,345 guild experience in 7 days\n"
        ),
        "{shown}"
    );
    // The guild data does not list Bob.
    let bob = card(&mut core, BOB);
    assert!(!bob.contains("guild experience"), "{bob}");
}

#[test]
fn a_second_card_within_an_hour_uses_the_cached_guild() {
    let (mut core, later) = opened_with_key();
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later);
    let card = picks(&mut core, STEVE.as_str(), later + Duration::from_secs(3599));
    assert_eq!(fetches(&card), Vec::<&Fetch>::new());
    let shown = facts(&card);
    assert!(
        shown.contains("12,345 guild experience in 7 days"),
        "{shown}"
    );
}

#[test]
fn after_an_hour_only_a_card_reads_the_guild_again() {
    let (mut core, later) = opened_with_key();
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later);
    let ticks: Vec<Action> = (1..=120)
        .flat_map(|minute| core.handle(Event::Tick, later + Duration::from_secs(minute * 60)))
        .collect();
    assert_eq!(fetches(&ticks), Vec::<&Fetch>::new());
    let again = later + Duration::from_secs(121 * 60);
    let opened = officer_opens(&mut core, again);
    assert_eq!(fetches(&opened), Vec::<&Fetch>::new());
    let card = picks(&mut core, STEVE.as_str(), again);
    assert_eq!(fetches(&card), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
}

// Auto-link and automatic ranks are off, and the member list has a UUID for every member.
#[test]
fn for_two_days_no_timer_reads_the_guild() {
    let (mut core, start, mut actions) = logged_in((
        settings().with_auto_link(false).with_auto_ranks(false),
        super::auto_ranks::members(vec![]),
    ));
    let minute = |minutes: u64| start + Duration::from_secs(minutes * 60);
    actions.extend((1..=2 * 24 * 60).flat_map(|at| core.handle(Event::Tick, minute(at))));
    let guild = Fetch::Guild(BRIDGE_ACCOUNT);
    assert!(!fetches(&actions).contains(&&guild), "{actions:?}");
    let later = minute(2 * 24 * 60 + 1);
    officer_opens(&mut core, later);
    let card = picks(&mut core, STEVE.as_str(), later);
    assert_eq!(fetches(&card), [&guild]);
}

#[test]
fn without_a_key_the_guild_data_is_never_read() {
    let (mut core, later, started) = logged_in((settings().with_lookups(false), Kept::default()));
    let mut actions = started;
    actions.extend(core.handle(Event::Tick, later + Duration::from_secs(2 * 86_400)));
    assert!(
        !fetches(&actions).contains(&&Fetch::Guild(BRIDGE_ACCOUNT)),
        "{actions:?}"
    );
}

#[test]
fn without_a_key_the_page_and_the_card_ask_no_api() {
    let (mut core, now) = ready_core_with(settings().with_lookups(false));
    let opened = officer_opens(&mut core, now);
    assert_eq!(fetches(&opened), Vec::<&Fetch>::new());
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let listed = feed(&mut core, steve_offline(), later);
    // Only Mojang hears of Steve, whose name the directory does not know.
    assert_eq!(fetches(&listed), [&Fetch::UuidOfName("steve".into())]);
    assert!(edited(&listed).ends_with("⚫ Steve"));
    let card = picks(&mut core, STEVE.as_str(), later);
    assert_eq!(fetches(&card), Vec::<&Fetch>::new());
}

#[test]
fn the_list_shows_no_note_about_missing_guild_data() {
    for answer in [
        fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None),
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_NO_GUILD),
    ] {
        let (mut core, later) = opened_with_key();
        core.handle(answer, later);
        let shown = text(panel_of(&officer_presses(&mut core, "members:prev", later)));
        assert_eq!(
            shown,
            "## Member list\n**Sort by**\n3 members · 1 online now\n\
             **Guild Master**\n\
             🟢 TIDEWATERRRRRRRR\n\
             **Member**\n\
             ⚫ Bob\n\
             ⚫ Steve · seen <t:1690000000:R>"
        );
    }
}

#[test]
fn a_failed_read_after_a_good_one_keeps_the_good_data() {
    let (mut core, later) = opened_with_key();
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later);
    let again = later + Duration::from_secs(61 * 60);
    let card = picks(&mut core, STEVE.as_str(), again);
    assert_eq!(fetches(&card), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
    core.handle(
        fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None),
        again,
    );
    let card = picks(&mut core, STEVE.as_str(), again);
    let shown = facts(&card);
    assert!(
        shown.contains("12,345 guild experience in 7 days"),
        "{shown}"
    );
    let list = text(panel_of(&officer_presses(&mut core, "members:back", again)));
    assert!(list.ends_with("· joined <t:1700000000:D>"), "{list}");
}

// The Automatic ranks page is open, the guild answer is on its way, and the member list came.
fn ladder_opened() -> (Core, Instant) {
    let rules = vec![
        super::auto_ranks::rule("Member", None, None, None),
        super::auto_ranks::rule("Elite", Some(50_000), None, None),
    ];
    let (mut core, now) = ready_core_with((settings(), super::auto_ranks::members(rules)));
    ladder_opens(&mut core, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    (core, now + Duration::from_secs(6))
}

// The fetches that the opening sends.
fn ladder_opens(core: &mut Core, now: Instant) -> Vec<Fetch> {
    let opened = core.handle(
        member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let sent = fetches(&opened).into_iter().cloned().collect();
    sends_over_time(core, opened, now);
    let list = super::auto_ranks::ranked_list();
    feed(core, list, now + Duration::from_secs(6));
    sent
}

#[test]
fn the_automatic_ranks_preview_says_why_the_guild_data_is_missing() {
    const NO_GUILD: &str =
        "Hypixel shows the bridge account in no guild, so the guild data is missing.";
    const FAILED: &str = "The Hypixel API didn't answer, so the guild data is missing.";
    let (mut core, later) = ladder_opened();
    let shown = super::auto_ranks::preview(&mut core, later);
    assert!(
        shown.contains("-# Still reading the guild data from the Hypixel API."),
        "{shown}"
    );
    for (body, why) in [
        (HYPIXEL_NO_GUILD, NO_GUILD),
        ("<html>Bad Gateway</html>", FAILED),
    ] {
        let (mut core, later) = ladder_opened();
        core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), body), later);
        let shown = super::auto_ranks::preview(&mut core, later);
        assert!(shown.contains(why), "{body}: {shown}");
    }
}

#[test]
fn an_answer_without_a_guild_counts_for_an_hour_and_after_a_failed_read() {
    let no_guild = "Hypixel shows the bridge account in no guild, so the guild data is missing.";
    let (mut core, later) = ladder_opened();
    core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_NO_GUILD),
        later,
    );
    for (minutes, reads) in [(59, vec![]), (61, vec![Fetch::Guild(BRIDGE_ACCOUNT)])] {
        let again = later + Duration::from_secs(minutes * 60);
        let opened = ladder_opens(&mut core, again);
        assert_eq!(opened, reads, "{minutes} minutes");
        if !reads.is_empty() {
            core.handle(
                fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None),
                again,
            );
        }
        let shown = super::auto_ranks::preview(&mut core, again + Duration::from_secs(6));
        assert!(shown.contains(no_guild), "{minutes} minutes: {shown}");
    }
}

#[test]
fn the_automatic_ranks_preview_shows_old_guild_data_with_a_note() {
    let rules = vec![
        super::auto_ranks::rule("Member", None, None, None),
        super::auto_ranks::rule("Elite", Some(50_000), None, None),
    ];
    let (mut core, now) = ready_core_with((settings(), super::auto_ranks::members(rules)));
    let open = |core: &mut Core, now| {
        let opened = core.handle(
            member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
            now,
        );
        sends_over_time(core, opened, now);
        feed(
            core,
            super::auto_ranks::ranked_list(),
            now + Duration::from_secs(6),
        );
    };
    open(&mut core, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    let guild = super::auto_ranks::guild();
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild), now);
    let again = now + Duration::from_secs(61 * 60);
    open(&mut core, again);
    let later = again + Duration::from_secs(6);
    core.handle(
        fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None),
        later,
    );
    let shown = super::auto_ranks::preview(&mut core, later);
    assert!(shown.contains("Alex · Member → Elite"), "{shown}");
    assert!(
        shown.contains(
            "-# The Hypixel API didn't answer, so the guild data is from <t:1700000002:R>."
        ),
        "{shown}"
    );
}
