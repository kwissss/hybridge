// The bridge channel shows parts of the answer to !cw in bold, and the game gets the plain line.
use super::auto_rank_runs::logged_in;
use super::auto_ranks::members;
use super::coleweight::{asked, changed, coleweight, hidden};
use super::coleweight_gains::gained;
use super::coleweight_rounds::leaderboards_on;
use super::interaction_answers::slash_with;
use super::soopy::{alex_types, steve_types};
use super::*;

const PLAIN: &str = "Alex (Apple) has 1,491 coleweight (#6,560, top 4.93%).";
const BOLD: &str = "**Alex** (Apple) has **1,491** coleweight (**#6,560**, top **4.93%**).";

fn on_profile(profile: &str) -> String {
    changed(|body| {
        body["profile"] = profile.into();
        body["coleweight"] = 1_491.08.into();
        body["rank"] = 6_560.into();
        body["percentile"] = 4.93.into();
    })
}

fn post_to(channel: NonZeroU64, text: &str) -> Action {
    line_card_to(channel, said_card("TIDEWATERRRRRRRR", GRAY, &[text]))
}

fn prefix_in(channel: NonZeroU64) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        channel,
        ..message("!cw Alex")
    }))
}

// The last line that the game gets, and the last post in a bridge channel, while Hypixel shows
// each line back.
fn last_shown(core: &mut Core, actions: Vec<Action>, now: Instant) -> [Option<Action>; 2] {
    let (sent, others): (Vec<_>, Vec<_>) = shown_over_time(core, actions, now)
        .into_iter()
        .partition(|action| matches!(action, Action::SendInGame(_)));
    let mut posts = (others.into_iter()).filter(|action| matches!(action, Action::PostChat(_)));
    [sent.into_iter().next_back(), posts.next_back()]
}

#[test]
fn the_bridge_channel_shows_the_name_and_the_numbers_of_cw_in_bold() {
    for (gains, plain, bold) in [
        (vec![], PLAIN, BOLD),
        (vec![(ALEX, 9, 0.0), (ALEX, 0, 0.0)], PLAIN, BOLD),
        (
            vec![(ALEX, 9, 0.0), (ALEX, 0, 12.5)],
            "Alex (Apple) has 1,491 coleweight (#6,560, top 4.93%), +12.5 in 7 days.",
            "**Alex** (Apple) has **1,491** coleweight (**#6,560**, top **4.93%**), **+12.5** in 7 \
             days.",
        ),
    ] {
        for (typed, chat, channel) in [
            (alex_types("!cw"), "gc", GUILD_CHANNEL),
            (
                line("Officer > [VIP] Alex [Officer]: !cw"),
                "oc",
                OFFICER_CHANNEL,
            ),
            (prefix_in(GUILD_CHANNEL), "gc", GUILD_CHANNEL),
            (prefix_in(OFFICER_CHANNEL), "oc", OFFICER_CHANNEL),
        ] {
            let kept = Kept {
                coleweight: gained(&gains),
                ..members(vec![])
            };
            let (mut core, now, _) = logged_in((leaderboards_on(), kept));
            let mut actions = core.handle(typed, now);
            actions.extend(core.handle(fetched(coleweight(ALEX), &on_profile("Apple")), now));
            assert_eq!(
                last_shown(&mut core, actions, now),
                [
                    Some(Action::SendInGame(format!("{chat} {plain}"))),
                    Some(post_to(channel, bold))
                ]
            );
        }
    }
}

// Near the top, the place alone says how good it is. The card shows both.
#[test]
fn cw_leaves_the_percentage_out_below_1_percent() {
    for (place, percentile, plain, bold, fact) in [
        (1, 0.01, "#1", "**#1**", "top 0.01%"),
        (1_320, 0.99, "#1,320", "**#1,320**", "top 0.99%"),
        (
            1_333,
            1.0,
            "#1,333, top 1%",
            "**#1,333**, top **1%**",
            "top 1%",
        ),
    ] {
        let kept = Kept {
            coleweight: gained(&[(ALEX, 9, 0.0), (ALEX, 0, 12.5)]),
            ..members(vec![])
        };
        let (mut core, now, _) = logged_in((leaderboards_on(), kept));
        let body = changed(|body| {
            body["profile"] = "Apple".into();
            body["coleweight"] = 1_491.08.into();
            body["rank"] = place.into();
            body["percentile"] = percentile.into();
        });
        let mut actions = core.handle(alex_types("!cw"), now);
        actions.extend(core.handle(fetched(coleweight(ALEX), &body), now));
        let bold =
            format!("**Alex** (Apple) has **1,491** coleweight ({bold}), **+12.5** in 7 days.");
        assert_eq!(
            last_shown(&mut core, actions, now),
            [
                Some(Action::SendInGame(format!(
                    "gc Alex (Apple) has 1,491 coleweight ({plain}), +12.5 in 7 days."
                ))),
                Some(post_to(GUILD_CHANNEL, &bold))
            ]
        );
        // The answer still counts, so the card comes at once.
        let event = slash_with(OTHER_CHANNEL, "coleweight", &["Alex"]);
        let shown = core.handle(event, now + Duration::from_secs(20));
        let card = shown.iter().find_map(|action| match action {
            Action::EditResponse { card, .. } => Some(facts_of(card)),
            _ => None,
        });
        assert!(
            (card.unwrap()).contains(&("Leaderboard".into(), fact.into())),
            "{shown:?}"
        );
    }
}

// A filtered phrase can start in a bold part and end in a plain one, so a changed line has no bold.
#[test]
fn a_line_of_cw_that_the_game_gets_changed_shows_without_bold() {
    let cut = format!("Alex ({}…", "a".repeat(243));
    let rows = [
        (
            "a filtered name",
            "ALEX",
            "Apple",
            "[censored] (Apple) has 1,491 coleweight (#6,560, top 4.93%).",
            "[censored] (Apple) has 1,491 coleweight (#6,560, top 4.93%).",
        ),
        (
            "a filtered profile",
            "apple",
            "Apple",
            "Alex ([censored]) has 1,491 coleweight (#6,560, top 4.93%).",
            "Alex ([censored]) has 1,491 coleweight (#6,560, top 4.93%).",
        ),
        (
            "a phrase over the name and the profile",
            "alex apple",
            "Apple",
            "[censored]) has 1,491 coleweight (#6,560, top 4.93%).",
            "[censored]) has 1,491 coleweight (#6,560, top 4.93%).",
        ),
        (
            "a rewrite for Hypixel",
            "badword",
            "ez",
            "Alex (_ez) has 1,491 coleweight (#6,560, top 4.93%).",
            "Alex (\\_ez) has 1,491 coleweight (#6,560, top 4.93%).",
        ),
        ("the length limit", "badword", &"a".repeat(300), &cut, &cut),
        ("no change", "badword", "Apple", PLAIN, BOLD),
    ];
    for (row, filtered, profile, game, discord) in rows {
        let settings = leaderboards_on().with_filtered_words(vec![filtered.into()]);
        let (mut core, now, _) = logged_in((settings, members(vec![])));
        let mut actions = core.handle(alex_types("!cw"), now);
        actions.extend(core.handle(fetched(coleweight(ALEX), &on_profile(profile)), now));
        assert_eq!(
            last_shown(&mut core, actions, now),
            [Some(gc(game)), Some(post_to(GUILD_CHANNEL, discord))],
            "{row}"
        );
    }
}

// What the game and the bridge channel get for !cw _Steve_ after this answer of the service.
fn shown_for_steve(body: &str) -> [Option<Action>; 2] {
    let kept = Kept {
        player_names: player_links::directory_knows(&["Alex", "_Steve_"]),
        ..Kept::default()
    };
    let (mut core, now) = settled_core_with((leaderboards_on(), kept));
    let mut actions = core.handle(alex_types("!cw _Steve_"), now);
    let steve = coleweight(player_links::uuid_for("_Steve_"));
    actions.extend(core.handle(fetched(steve, body), now));
    last_shown(&mut core, actions, now)
}

#[test]
fn cw_shows_markdown_in_the_name_and_the_profile_as_typed_beside_the_bold() {
    let game = "_Steve_ (*Apple*) has 1,491 coleweight (#6,560, top 4.93%).";
    let discord = "**\\_Steve\\_** (\\*Apple\\*) has **1,491** coleweight (**#6,560**, top \
                   **4.93%**).";
    assert_eq!(
        shown_for_steve(&on_profile("*Apple*")),
        [Some(gc(game)), Some(post_to(GUILD_CHANNEL, discord))]
    );
}

#[test]
fn an_answer_without_bold_is_the_line_of_the_game_with_its_markdown_escaped() {
    let game = "_Steve_'s SkyBlock API is hidden, so there's no coleweight.";
    let discord = "\\_Steve\\_'s SkyBlock API is hidden, so there's no coleweight.";
    assert_eq!(
        shown_for_steve(&hidden()),
        [Some(gc(game)), Some(post_to(GUILD_CHANNEL, discord))]
    );
}

// Steve asks for the same player within the minute that an answer counts.
#[test]
fn cw_shows_an_answer_from_the_cache_in_bold_too() {
    let (mut core, now, _) = logged_in((leaderboards_on(), members(vec![])));
    let mut actions = core.handle(alex_types("!cw"), now);
    actions.extend(core.handle(fetched(coleweight(ALEX), &on_profile("Apple")), now));
    last_shown(&mut core, actions, now);
    let later = now + Duration::from_secs(20);
    let actions = core.handle(steve_types("!cw Alex"), later);
    assert_eq!(asked(&actions), []);
    assert_eq!(
        last_shown(&mut core, actions, later),
        [Some(gc(PLAIN)), Some(post_to(GUILD_CHANNEL, BOLD))]
    );
}

// Hypixel refuses the line as a repeat, and then shows it with an ending or refuses it again.
// The line has 54 characters, and 0.18 of 54 rounds up to 10, so the ending has 11 dots.
#[test]
fn cw_that_hypixel_refuses_as_a_repeat_shows_in_bold_without_the_ending() {
    let with_ending = format!("{PLAIN} ...........");
    for end in [echo(&with_ending), line(REPEAT)] {
        let (mut core, now, _) = logged_in((leaderboards_on(), members(vec![])));
        core.handle(alex_types("!cw"), now);
        let sent = core.handle(fetched(coleweight(ALEX), &on_profile("Apple")), now);
        assert_eq!(sends(sent), [gc(PLAIN)]);
        let post = post_to(GUILD_CHANNEL, BOLD);
        let refused = core.handle(line(REPEAT), now + Duration::from_millis(100));
        assert!(!refused.contains(&post), "{refused:?}");
        let again = core.handle(Event::Tick, now + Duration::from_millis(500));
        assert_eq!(sends(again), [gc(&with_ending)]);
        let done = core.handle(end, now + Duration::from_millis(600));
        assert!(done.contains(&post), "{done:?}");
    }
}

#[test]
fn a_slash_command_sends_the_plain_line_and_posts_nothing_in_the_bridge_channel() {
    let (mut core, now, _) = logged_in((leaderboards_on(), members(vec![])));
    let mut actions = core.handle(slash_in(GUILD_CHANNEL, "coleweight", Some("Alex")), now);
    actions.extend(core.handle(fetched(coleweight(ALEX), &on_profile("Apple")), now));
    assert_eq!(last_shown(&mut core, actions, now), [Some(gc(PLAIN)), None]);
}
