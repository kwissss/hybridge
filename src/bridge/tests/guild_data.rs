use super::members_page::{
    BRIDGE_ACCOUNT, HYPIXEL_GUILD, edited, feed, fetches, officer_opens, opened_with_key,
    steve_and_bob_offline, steve_offline,
};
use super::panel::member_press;
use super::*;

// Hypixel's answer about Notch, who is in no guild.
const HYPIXEL_NO_GUILD: &str = include_str!("fixtures/hypixel_no_guild.json");

#[test]
fn with_a_key_the_page_shows_guild_experience_and_the_join_date() {
    let (mut core, later) = opened_with_key();
    // The member list edited the page, and the next edit can come 2 seconds later.
    let answer = core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD),
        later + Duration::from_secs(2),
    );
    assert_eq!(
        edited(&answer),
        "## Member list\n3 members · 1 online now\n\
         **Guild Master**\n\
         🟢 TIDEWATERRRRRRRR · 0 guild experience in 7 days · joined <t:1690000000:D>\n\
         **Member**\n\
         ⚫ Bob\n\
         ⚫ Steve · seen <t:1690000000:R> · 12,345 guild experience in 7 days · joined <t:1700000000:D>"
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
fn a_second_opening_within_an_hour_uses_the_cached_guild() {
    let (mut core, later) = opened_with_key();
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later);
    guild_info_sent(&mut core, later);
    let again = later + Duration::from_secs(59 * 60);
    let opened = officer_opens(&mut core, again);
    assert_eq!(fetches(&opened), Vec::<&Fetch>::new());
    sends_over_time(&mut core, opened, again);
    let listed = feed(&mut core, steve_offline(), again + Duration::from_secs(6));
    assert_eq!(fetches(&listed), Vec::<&Fetch>::new());
    let shown = edited(&listed);
    assert!(
        shown.contains("⚫ Steve · seen <t:1690000000:R> · 12,345 guild experience in 7 days"),
        "{shown}"
    );
}

#[test]
fn after_an_hour_only_an_opening_reads_the_guild_again() {
    let (mut core, later) = opened_with_key();
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later);
    let ticks: Vec<Action> = (1..=120)
        .flat_map(|minute| core.handle(Event::Tick, later + Duration::from_secs(minute * 60)))
        .collect();
    assert_eq!(fetches(&ticks), Vec::<&Fetch>::new());
    let opened = officer_opens(&mut core, later + Duration::from_secs(121 * 60));
    assert_eq!(fetches(&opened), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
}

#[test]
fn without_a_key_the_page_asks_no_api() {
    let (mut core, now) = ready_core_with(settings().with_lookups(false));
    let opened = officer_opens(&mut core, now);
    assert_eq!(fetches(&opened), Vec::<&Fetch>::new());
    sends_over_time(&mut core, opened, now);
    let listed = feed(&mut core, steve_offline(), now + Duration::from_secs(6));
    // Only Mojang hears of Steve, whose name the directory does not know.
    assert_eq!(fetches(&listed), [&Fetch::UuidOfName("steve".into())]);
    assert!(edited(&listed).ends_with("⚫ Steve"));
}

#[test]
fn a_failed_guild_answer_shows_the_game_data_with_a_note() {
    let (mut core, later) = opened_with_key();
    let answer = core.handle(
        fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None),
        later + Duration::from_secs(2),
    );
    assert_eq!(
        edited(&answer),
        "## Member list\n3 members · 1 online now\n\
         **Guild Master**\n\
         🟢 TIDEWATERRRRRRRR\n\
         **Member**\n\
         ⚫ Bob\n\
         ⚫ Steve · seen <t:1690000000:R>\n\
         -# The Hypixel API didn't answer, so the guild data is missing."
    );
}

#[test]
fn a_failed_read_after_a_good_one_keeps_the_good_data_with_a_note() {
    let (mut core, later) = opened_with_key();
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later);
    guild_info_sent(&mut core, later);
    let again = later + Duration::from_secs(61 * 60);
    let opened = officer_opens(&mut core, again);
    assert_eq!(fetches(&opened), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
    sends_over_time(&mut core, opened, again);
    feed(&mut core, steve_offline(), again + Duration::from_secs(6));
    let answer = core.handle(
        fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None),
        again + Duration::from_secs(8),
    );
    assert_eq!(
        edited(&answer),
        "## Member list\n2 members · 1 online now\n\
         **Guild Master**\n\
         🟢 TIDEWATERRRRRRRR · 0 guild experience in 7 days · joined <t:1690000000:D>\n\
         **Member**\n\
         ⚫ Steve · seen <t:1690000000:R> · 12,345 guild experience in 7 days · joined <t:1700000000:D>\n\
         -# The Hypixel API didn't answer, so the guild data is from <t:1700000008:R>."
    );
}

#[test]
fn an_answer_without_a_guild_shows_the_game_data_with_its_own_note() {
    let (mut core, later) = opened_with_key();
    let answer = core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_NO_GUILD),
        later + Duration::from_secs(2),
    );
    assert_eq!(
        edited(&answer),
        "## Member list\n3 members · 1 online now\n\
         **Guild Master**\n\
         🟢 TIDEWATERRRRRRRR\n\
         **Member**\n\
         ⚫ Bob\n\
         ⚫ Steve · seen <t:1690000000:R>\n\
         -# Hypixel shows the bridge account in no guild, so the guild data is missing."
    );
}

#[test]
fn a_failed_read_after_an_answer_without_a_guild_keeps_its_note() {
    let (mut core, later) = opened_with_key();
    core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_NO_GUILD),
        later,
    );
    guild_info_sent(&mut core, later);
    let again = later + Duration::from_secs(61 * 60);
    let opened = officer_opens(&mut core, again);
    assert_eq!(fetches(&opened), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
    let mut actions = opened;
    actions.extend(core.handle(
        fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None),
        again,
    ));
    sends_over_time(&mut core, actions, again);
    let listed = feed(&mut core, steve_offline(), again + Duration::from_secs(6));
    let shown = edited(&listed);
    assert!(
        shown.ends_with(
            "\n-# Hypixel shows the bridge account in no guild, so the guild data is missing."
        ),
        "{shown}"
    );
}

#[test]
fn a_body_that_does_not_parse_shows_that_the_api_did_not_answer() {
    let (mut core, later) = opened_with_key();
    let answer = core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), "<html>Bad Gateway</html>"),
        later + Duration::from_secs(2),
    );
    let shown = edited(&answer);
    assert!(
        shown.ends_with("\n-# The Hypixel API didn't answer, so the guild data is missing."),
        "{shown}"
    );
}

#[test]
fn an_opening_within_an_hour_uses_the_cached_answer_without_a_guild() {
    let (mut core, later) = opened_with_key();
    core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_NO_GUILD),
        later,
    );
    guild_info_sent(&mut core, later);
    let again = later + Duration::from_secs(59 * 60);
    let opened = officer_opens(&mut core, again);
    assert_eq!(fetches(&opened), Vec::<&Fetch>::new());
    sends_over_time(&mut core, opened, again);
    let listed = feed(&mut core, steve_offline(), again + Duration::from_secs(6));
    let shown = edited(&listed);
    assert!(
        shown.ends_with(
            "\n-# Hypixel shows the bridge account in no guild, so the guild data is missing."
        ),
        "{shown}"
    );
}

#[test]
fn the_members_page_and_automatic_ranks_wait_for_the_guild_data_with_the_same_words() {
    let reading = "-# Still reading the guild data from the Hypixel API.";
    let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "Steve", 1_690_000_000)]));
    let opened = officer_opens(&mut core, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let listed = feed(
        &mut core,
        steve_and_bob_offline(),
        now + Duration::from_secs(6),
    );
    let shown = edited(&listed);
    assert!(shown.ends_with(reading), "{shown}");
    let rules = vec![
        super::auto_ranks::rule("Member", None, None, None),
        super::auto_ranks::rule("Elite", Some(50_000), None, None),
    ];
    let (mut core, now) = ready_core_with((settings(), super::auto_ranks::members(rules)));
    let opened = core.handle(
        member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, super::auto_ranks::ranked_list(), later);
    let shown = super::auto_ranks::preview(&mut core, later);
    assert!(shown.contains(reading), "{shown}");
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
