use super::members_page::{BRIDGE_ACCOUNT, HYPIXEL_GUILD, fetches, officer_opens};
use super::player_directory::guild_with;
use super::*;

const MINUTE: Duration = Duration::from_secs(60);

// The player directory knows the members, and the guild data was read before the start, so the
// core has none and asks for none by itself.
fn week_core() -> (Core, Instant) {
    settled_core_with(Kept {
        player_names: super::auto_links::directory_knows(&["Steve", "Alex", "Bob"]),
        ..guild_data_read()
    })
}

fn top(core: &mut Core, period: &str, token: &str, now: Instant) -> Vec<Action> {
    let mut event = slash("top", 7, token);
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![period.into()];
    }
    core.handle(event, now)
}

fn deferred(token: &str) -> Action {
    Action::Respond {
        interaction: interaction(token),
        response: Response::Deferred { ephemeral: false },
    }
}

fn shown(actions: &[Action], token: &str) -> Card {
    let cards: Vec<&Card> = (actions.iter())
        .filter_map(|action| match action {
            Action::EditResponse {
                interaction: edited,
                card,
            } if *edited == interaction(token) => Some(card),
            _ => None,
        })
        .collect();
    let [card] = cards.as_slice() else {
        panic!("{actions:?}");
    };
    (*card).clone()
}

fn guild_answers(core: &mut Core, body: &str, now: Instant) -> Vec<Action> {
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), body), now)
}

fn guild_fails(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(
        fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None),
        now,
    )
}

// The card of /top week for a guild of 13, for the render test too.
pub(super) fn full_top() -> Card {
    let players: Vec<(PlayerUuid, String)> = (1..=13)
        .map(|index| {
            (
                PlayerUuid::parse(&format!("{index:032x}")).unwrap(),
                format!("player_{index}"),
            )
        })
        .collect();
    let rows: Vec<(PlayerUuid, &str, u64)> = (players.iter())
        .map(|(uuid, name)| (*uuid, name.as_str(), 1_690_000_000))
        .collect();
    let mut kept = seen_members(&rows);
    kept.last_guild_data_read = Some(wall(0));
    let (mut core, now) = settled_core_with(kept);
    top(&mut core, "week", "t1", now);
    let earned: Vec<(PlayerUuid, u64)> = (players.iter())
        .zip(1..)
        .map(|((uuid, _), nth)| (*uuid, nth * 1_000))
        .collect();
    let answered = guild_answers(&mut core, &guild_with(&earned), now);
    shown(&answered, "t1")
}

#[test]
fn top_without_a_period_or_for_today_shows_hypixels_own_list() {
    for period in ["", "today"] {
        let (mut core, now) = week_core();
        assert_eq!(
            top(&mut core, period, "t1", now),
            [deferred("t1"), Action::SendInGame("g top".into())],
            "{period:?}"
        );
        let answer_line = "No one earned guild experience on the 11/29/2026.";
        assert_eq!(
            core.handle(line(answer_line), now),
            [Action::EditResponse {
                interaction: interaction("t1"),
                card: answer("Top Members", answer_line, GREEN),
            }],
            "{period:?}"
        );
    }
}

#[test]
fn the_week_waits_for_the_guild_data_and_sorts_by_the_7_days() {
    let (mut core, now) = week_core();
    let asked = top(&mut core, "week", "t1", now);
    assert_eq!(asked[0], deferred("t1"));
    assert_eq!(fetches(&asked), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
    assert!(
        !asked.contains(&Action::SendInGame("g top".into())),
        "{asked:?}"
    );
    // A second member waits for the same read.
    let mut second = slash("top", 8, "t2");
    if let Event::SlashCommand(slash) = &mut second {
        slash.arguments = vec!["week".into()];
    }
    assert!(core.handle(second, now).contains(&deferred("t2")));
    let guild = format!(
        r#"{{"success":true,"guild":{{"members":[
            {{"uuid":"{STEVE}","joined":1680000000000,"expHistory":{{"2026-12-17":900,"2026-12-16":0}}}},
            {{"uuid":"{ALEX}","joined":1680000000000,"expHistory":{{"2026-12-17":100,"2026-12-16":12000}}}},
            {{"uuid":"{BOB}","joined":1680000000000,"expHistory":{{"2026-12-17":0,"2026-12-16":0}}}}
        ]}}}}"#
    );
    let answered = guild_answers(&mut core, &guild, now);
    let card = answer(
        "Top Members",
        "The guild earned 13,000 guild experience in 7 days.\n\
         1. Alex · 12,100\n\
         2. Steve · 900\n\
         -# The guild data is from <t:1700000003:R>.",
        GREEN,
    );
    assert_eq!(shown(&answered, "t1"), card);
    assert_eq!(shown(&answered, "t2"), card);
}

#[test]
fn the_week_shows_the_first_10_and_counts_the_rest() {
    assert_eq!(
        full_top(),
        answer(
            "Top Members",
            "The guild earned 91,000 guild experience in 7 days.\n\
             1. player\\_13 · 13,000\n\
             2. player\\_12 · 12,000\n\
             3. player\\_11 · 11,000\n\
             4. player\\_10 · 10,000\n\
             5. player\\_9 · 9,000\n\
             6. player\\_8 · 8,000\n\
             7. player\\_7 · 7,000\n\
             8. player\\_6 · 6,000\n\
             9. player\\_5 · 5,000\n\
             10. player\\_4 · 4,000\n\
             and 3 more.\n\
             -# The guild data is from <t:1700000003:R>.",
            GREEN
        )
    );
}

#[test]
fn a_week_without_experience_says_so() {
    let (mut core, now) = week_core();
    top(&mut core, "week", "t1", now);
    let answered = guild_answers(&mut core, &guild_with(&[(STEVE, 0)]), now);
    assert_eq!(
        shown(&answered, "t1"),
        answer(
            "Top Members",
            "Nobody earned guild experience in 7 days.\n\
             -# The guild data is from <t:1700000003:R>.",
            GREEN
        )
    );
}

// A member card takes the cached answer too, which must not make the data look new.
#[test]
fn within_an_hour_the_week_shows_the_last_read_with_its_age() {
    let (mut core, now) = week_core();
    top(&mut core, "week", "t1", now);
    guild_answers(&mut core, &guild_with(&[(STEVE, 500)]), now);
    officer_opens(&mut core, now + 30 * MINUTE);
    super::member_card::picks(&mut core, STEVE.as_str(), now + 30 * MINUTE);
    let again = top(&mut core, "week", "t2", now + 59 * MINUTE);
    assert_eq!(fetches(&again), Vec::<&Fetch>::new());
    let text = card_text(&shown(&again, "t2")).clone();
    assert!(text.ends_with("from <t:1700000003:R>."), "{text}");
    let old = top(&mut core, "week", "t3", now + 61 * MINUTE);
    assert_eq!(fetches(&old), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
    assert!(
        !old.iter()
            .any(|action| matches!(action, Action::EditResponse { .. })),
        "{old:?}"
    );
    let answered = guild_answers(&mut core, &guild_with(&[(STEVE, 700)]), now + 62 * MINUTE);
    let text = card_text(&shown(&answered, "t3")).clone();
    assert!(text.contains("1. Steve · 700"), "{text}");
    assert!(text.ends_with("from <t:1700003723:R>."), "{text}");
}

#[test]
fn a_member_who_left_since_the_read_is_not_on_the_list() {
    let (mut core, now) = week_core();
    top(&mut core, "week", "t1", now);
    guild_answers(&mut core, &guild_with(&[(STEVE, 500), (ALEX, 400)]), now);
    core.handle(line("[VIP] Steve left the guild!"), now + MINUTE);
    let again = top(&mut core, "week", "t2", now + 2 * MINUTE);
    let text = card_text(&shown(&again, "t2")).clone();
    assert!(text.contains("1. Alex · 400"), "{text}");
    assert!(!text.contains("Steve"), "{text}");
}

// The cached answer still holds the join date from before the member left.
#[test]
fn a_cached_answer_keeps_the_new_join_date_of_a_member_who_came_back() {
    let (mut core, now) = week_core();
    top(&mut core, "week", "t1", now);
    guild_answers(&mut core, &guild_with(&[(STEVE, 500)]), now);
    core.handle(line("[VIP] Steve left the guild!"), now + MINUTE);
    let back = core.handle(line("[VIP] Steve joined the guild!"), now + 2 * MINUTE);
    let joined = Action::Save(Part::JoinDates(vec![JoinDate {
        uuid: STEVE,
        joined: unix_time(1_700_000_123),
        celebrated: None,
    }]));
    assert!(back.contains(&joined), "{back:?}");
    let again = top(&mut core, "week", "t2", now + 3 * MINUTE);
    shown(&again, "t2");
    let saves: Vec<&Action> = (again.iter())
        .filter(|action| matches!(action, Action::Save(_)))
        .collect();
    assert_eq!(saves, Vec::<&Action>::new());
}

#[test]
fn for_5_minutes_after_a_failed_read_the_week_answers_without_a_new_one() {
    let missing = "The Hypixel API didn't answer, so the guild data is missing.";
    let old = "The guild earned 500 guild experience in 7 days.\n\
               1. Steve · 500\n\
               -# The Hypixel API didn't answer, so the guild data is from <t:1700000003:R>.";
    for (read_before, text, color) in [(false, missing, RED), (true, old, GREEN)] {
        let (mut core, mut now) = week_core();
        if read_before {
            top(&mut core, "week", "t0", now);
            guild_answers(&mut core, &guild_with(&[(STEVE, 500)]), now);
            now += 61 * MINUTE;
        }
        top(&mut core, "week", "t1", now);
        guild_fails(&mut core, now + MINUTE);
        let soon = now + 6 * MINUTE - Duration::from_secs(10);
        assert_eq!(
            without_saves(top(&mut core, "week", "t2", soon)),
            [Action::Respond {
                interaction: interaction("t2"),
                response: Response::Card(answer("Top Members", text, color)),
            }],
            "{read_before}"
        );
        let later = top(&mut core, "week", "t3", now + 6 * MINUTE);
        assert_eq!(
            fetches(&later),
            [&Fetch::Guild(BRIDGE_ACCOUNT)],
            "{read_before}"
        );
    }
}

// Another member can ask while the page's read is on its way.
#[test]
fn the_week_waits_for_the_read_of_a_page_also_soon_after_a_failed_one() {
    let (mut core, now) = week_core();
    top(&mut core, "week", "t1", now);
    guild_fails(&mut core, now);
    let opened = core.handle(
        super::panel::member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now + MINUTE,
    );
    assert!(
        fetches(&opened).contains(&&Fetch::Guild(BRIDGE_ACCOUNT)),
        "{opened:?}"
    );
    let asked = top(&mut core, "week", "t2", now + MINUTE);
    assert!(asked.contains(&deferred("t2")), "{asked:?}");
    assert_eq!(fetches(&asked), Vec::<&Fetch>::new());
    let answered = guild_answers(&mut core, &guild_with(&[(STEVE, 500)]), now + MINUTE);
    let text = card_text(&shown(&answered, "t2")).clone();
    assert!(text.contains("1. Steve · 500"), "{text}");
}

#[test]
fn a_failed_read_says_so_or_shows_the_last_good_one_with_a_note() {
    let (mut core, now) = week_core();
    top(&mut core, "week", "t1", now);
    let failed = guild_fails(&mut core, now);
    assert_eq!(
        shown(&failed, "t1"),
        answer(
            "Top Members",
            "The Hypixel API didn't answer, so the guild data is missing.",
            RED
        )
    );
    let later = now + 5 * MINUTE;
    top(&mut core, "week", "t2", later);
    guild_answers(&mut core, HYPIXEL_GUILD, later);
    let old = later + 61 * MINUTE;
    top(&mut core, "week", "t3", old);
    let failed = guild_fails(&mut core, old);
    assert_eq!(
        shown(&failed, "t3"),
        answer(
            "Top Members",
            "The guild earned 12,345 guild experience in 7 days.\n\
             1. Steve · 12,345\n\
             -# The Hypixel API didn't answer, so the guild data is from <t:1700000303:R>.",
            GREEN
        )
    );
}

#[test]
fn the_week_says_what_it_needs_and_asks_no_api() {
    let refused = |text: &str| {
        [Action::Respond {
            interaction: interaction("t1"),
            response: Response::PrivateCard(answer("Top Members", text, RED)),
        }]
    };
    let (mut core, now) = settled_core_with(settings().with_lookups(false));
    assert_eq!(
        top(&mut core, "week", "t1", now),
        refused("Guild experience in 7 days needs a Hypixel API key. Ask an admin to set one.")
    );
    let mut core = core_from(settings());
    assert_eq!(
        top(&mut core, "week", "t1", Instant::now())
            .into_iter()
            .filter(|action| matches!(action, Action::Respond { .. } | Action::Fetch(_)))
            .collect::<Vec<_>>(),
        refused("The bridge is not connected to Hypixel.")
    );
    let (mut core, now) = week_core();
    core.handle(line(super::account_leaves::KICKED), now);
    assert_eq!(
        top(&mut core, "week", "t1", now)
            .into_iter()
            .filter(|action| matches!(action, Action::Respond { .. } | Action::Fetch(_)))
            .collect::<Vec<_>>(),
        refused("The bridge account isn't in a guild.")
    );
}
