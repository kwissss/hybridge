use super::auto_rank_runs::{logged_in, on};
use super::auto_ranks::{MOJANG_DAVE, guild, profile, rule};
use super::interaction_answers::slash_with;
use super::members_page::{BRIDGE_ACCOUNT, card_reads_guild, feed, fetches, list_of, listed};
use super::player_directory::guild_with;
use super::purge::LONG_AGO;
use super::*;

const DAY: Duration = Duration::from_secs(86_400);

// No run of automatic ranks is due.
pub(super) fn start(rules: Vec<RankRule>) -> (Settings, Kept) {
    let (settings, kept) = on(rules);
    let kept = Kept {
        last_rank_run: Some(wall(0)),
        ..kept
    };
    (settings, kept)
}

pub(super) fn with_guild_data(start: (Settings, Kept)) -> (Core, Instant) {
    let (mut core, now, _) = logged_in(start);
    card_reads_guild(
        &mut core,
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild()),
        now,
    );
    (core, now)
}

pub(super) fn member_start() -> RankRule {
    rule("Member", None, None, None)
}

fn profile_reads(actions: &[Action]) -> usize {
    (fetches(actions).iter())
        .filter(|fetch| matches!(fetch, Fetch::Profiles(_)))
        .count()
}

fn typed(command: &str) -> Event {
    line(&format!("Guild > [MVP+] Alex [Member]: {command}"))
}

pub(super) fn asked(player: &str) -> Event {
    slash_with(OTHER_CHANNEL, "nextrank", &[player])
}

// Hypixel answers the lookup of Alex, if one went out, with this SkyBlock experience.
pub(super) fn answered(
    core: &mut Core,
    event: Event,
    experience: u64,
    now: Instant,
) -> Vec<Action> {
    let mut actions = core.handle(event, now);
    if profile_reads(&actions) > 0 {
        let profile = profile(ALEX, experience);
        actions.extend(core.handle(fetched(Fetch::Profiles(ALEX), &profile), now));
    }
    actions
}

pub(super) fn answer_card(actions: Vec<Action>) -> Card {
    let mut cards = actions.into_iter().filter_map(|action| match action {
        Action::EditResponse { card, .. }
        | Action::Respond {
            response: Response::Card(card),
            ..
        } => Some(card),
        _ => None,
    });
    cards.next_back().expect("a card")
}

// Alex is 231 days in the guild, with 60,000 guild experience in 7 days.
pub(super) fn open_and_met_card() -> Card {
    let rules = vec![
        member_start(),
        rule("Elite", Some(50_000), Some(300), Some(200)),
    ];
    let (mut core, now) = with_guild_data(start(rules));
    answer_card(answered(&mut core, asked("Alex"), 18_850, now))
}

#[test]
fn nextrank_shows_the_conditions_of_the_next_rank_and_the_rank_that_the_member_gets() {
    let cases = [
        (
            "open and met",
            vec![rule("Elite", Some(50_000), Some(300), Some(200))],
            "Alex's next rank is Elite, with SkyBlock level 188 of 200, 231 of 300 days in the guild and 60,000 of 50,000 guild experience in 7 days.",
            "Alex's next rank is Elite.\n\
             SkyBlock level 188 of 200\n\
             231 of 300 days in the guild\n\
             ✅ 60,000 of 50,000 guild experience in 7 days\n\
             -# Read from Hypixel <t:1700000004:R>.",
        ),
        (
            "all met",
            vec![rule("Elite", None, Some(231), Some(188))],
            "Alex's next rank is Elite, with SkyBlock level 188 of 188 and 231 of 231 days in the guild. They get Elite now.",
            "Alex's next rank is Elite.\n\
             ✅ SkyBlock level 188 of 188\n\
             ✅ 231 of 231 days in the guild\n\
             They get Elite now.\n\
             -# Read from Hypixel <t:1700000004:R>.",
        ),
        (
            "a higher rank met too",
            vec![
                rule("Elite", None, Some(200), None),
                rule("Officer", Some(60_000), None, None),
            ],
            "Alex's next rank is Elite, with 231 of 200 days in the guild. They get Officer now.",
            "Alex's next rank is Elite.\n\
             ✅ 231 of 200 days in the guild\n\
             They get Officer now.",
        ),
        (
            "only a higher rank met, by a level that the next rank does not ask for",
            vec![
                rule("Elite", None, Some(300), None),
                rule("Officer", None, None, Some(188)),
            ],
            "Alex's next rank is Elite, with 231 of 300 days in the guild. They get Officer now.",
            "Alex's next rank is Elite.\n\
             231 of 300 days in the guild\n\
             They get Officer now.\n\
             -# Read from Hypixel <t:1700000004:R>.",
        ),
        (
            "a rank that the bridge account can't give",
            vec![
                rule("Officer", None, Some(300), None),
                rule("Guild Master", None, Some(1), None),
            ],
            "Alex's next rank is Officer, with 231 of 300 days in the guild.",
            "Alex's next rank is Officer.\n231 of 300 days in the guild",
        ),
    ];
    for (name, higher, game, discord) in cases {
        let rules: Vec<RankRule> = [member_start()].into_iter().chain(higher).collect();
        let (mut core, now) = with_guild_data(start(rules.clone()));
        let actions = answered(&mut core, typed("!nextrank Alex"), 18_850, now);
        let mut sent = sends_over_time(&mut core, actions, now);
        sent.retain(|action| !matches!(action, Action::SendInGame(line) if line.starts_with("g ")));
        assert_eq!(sent, [gc(game)], "{name}");
        let (mut core, now) = with_guild_data(start(rules));
        let card = answer_card(answered(&mut core, asked("Alex"), 18_850, now));
        assert_eq!(card_text(&card), discord, "{name}");
        assert_eq!(card.head, Some(CardHead::Thumbnail(ALEX)), "{name}");
    }
}

#[test]
fn nextrank_without_a_name_looks_up_the_caller() {
    let text = "Alex's next rank is Elite, with 231 of 300 days in the guild.";
    let start = || {
        let (settings, kept) = start(vec![member_start(), rule("Elite", None, Some(300), None)]);
        let links = vec![Link {
            uuid: ALEX,
            ..auto_links::link(7, "Steve")
        }];
        (settings, Kept { links, ..kept })
    };
    let (mut core, now) = with_guild_data(start());
    let actions = core.handle(typed("!nextrank"), now);
    assert_eq!(sends_over_time(&mut core, actions, now), [gc(text)]);
    let (mut core, now) = with_guild_data(start());
    let card = answer_card(core.handle(asked(""), now));
    assert!(card_text(&card).starts_with("Alex's next rank is Elite."));
    // Member 8 has no link.
    let mut event = slash("nextrank", 8, "t2");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![String::new()];
    }
    let card = answer_card(core.handle(event, now));
    assert_eq!(
        card_text(&card),
        "Name a player, for example /nextrank PolarBlunk, or link your Minecraft account with /link."
    );
}

#[test]
fn a_value_that_is_not_known_says_so_beside_the_others() {
    let rules = vec![
        member_start(),
        rule("Elite", Some(50_000), Some(200), Some(200)),
    ];
    // Neither the guild data nor the profile comes, and the join date comes from the guild data.
    let (mut core, now, _) = logged_in(start(rules.clone()));
    let mut actions = core.handle(typed("!nextrank Alex"), now);
    for fetch in [Fetch::Profiles(ALEX), Fetch::Guild(BRIDGE_ACCOUNT)] {
        let failed = fetched_with_limit(fetch, 500, "", None);
        actions.extend(core.handle(failed, now));
    }
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc(
            "Alex's next rank is Elite, with SkyBlock level unknown of 200, unknown of 200 days in the guild and unknown of 50,000 guild experience in 7 days."
        )]
    );
    // Only the profile does not come.
    let (mut core, now) = with_guild_data(start(rules.clone()));
    core.handle(asked("Alex"), now);
    let failed = fetched_with_limit(Fetch::Profiles(ALEX), 500, "", None);
    let card = answer_card(core.handle(failed, now));
    assert_eq!(
        card_text(&card),
        "Alex's next rank is Elite.\n\
         SkyBlock level unknown of 200\n\
         ✅ 231 of 200 days in the guild\n\
         ✅ 60,000 of 50,000 guild experience in 7 days"
    );
    // Without a key, nothing asks Hypixel.
    let (settings, kept) = start(rules);
    let (mut core, now, _) = logged_in((settings.with_lookups(false), kept));
    let actions = core.handle(asked("Alex"), now);
    assert_eq!(profile_reads(&actions), 0);
    assert!(card_text(&answer_card(actions)).contains("SkyBlock level unknown of 200"));
}

// A read in the background failed a moment ago, so the command sends no other one.
#[test]
fn guild_experience_is_unknown_during_the_pause_after_a_failed_read() {
    let rules = vec![member_start(), rule("Elite", Some(50_000), None, None)];
    let (mut core, now) = with_guild_data(start(rules));
    let later = now + DAY + Duration::from_secs(60);
    core.handle(Event::Tick, later);
    for wait in [0, 30, 150, 450] {
        let at = later + Duration::from_secs(wait);
        core.handle(Event::Tick, at);
        let failed = fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 500, "", None);
        core.handle(failed, at);
    }
    let actions = core.handle(asked("Alex"), later + Duration::from_secs(451));
    assert!(!fetches(&actions).contains(&&Fetch::Guild(BRIDGE_ACCOUNT)));
    let card = answer_card(actions);
    assert_eq!(
        card_text(&card),
        "Alex's next rank is Elite.\nunknown of 50,000 guild experience in 7 days"
    );
}

#[test]
fn each_case_without_a_next_rank_has_a_text_of_its_own() {
    let rules = || {
        vec![
            member_start(),
            rule("Elite", None, Some(300), None),
            rule("Officer", None, Some(400), None),
        ]
    };
    let without_elite = vec![member_start(), rule("Officer", None, Some(400), None)];
    let demoted = "[MVP] Carl was demoted from Elite to Member";
    let joined = "[MVP] Dave joined the guild!";
    let cases = [
        (
            "off",
            rules(),
            None,
            "Alex",
            "Officers give the ranks in this guild.",
        ),
        (
            "no higher rank",
            rules(),
            None,
            "Steve",
            "Steve has the rank Officer, and automatic ranks give no higher one.",
        ),
        (
            "a rank without a rule",
            without_elite,
            None,
            "Carl",
            "Automatic ranks don't change Carl's rank.",
        ),
        (
            "the bridge account",
            rules(),
            None,
            "TIDEWATERRRRRRRR",
            "Automatic ranks don't change TIDEWATERRRRRRRR's rank.",
        ),
        (
            "outside the guild",
            rules(),
            None,
            "Dave",
            "Dave isn't in the guild.",
        ),
        (
            "demoted",
            rules(),
            Some(demoted),
            "Carl",
            "Carl was demoted, so the officers decide on their next rank.",
        ),
        (
            "joined after the member list",
            rules(),
            Some(joined),
            "Dave",
            "Dave's guild rank is not known yet. Try again in a minute.",
        ),
    ];
    for (name, rules, before, player, text) in cases {
        let ask = |event: Event| {
            let (settings, kept) = start(rules.clone());
            let settings = settings.with_auto_ranks(name != "off");
            let (mut core, now) = with_guild_data((settings, kept));
            if let Some(before) = before {
                core.handle(line(before), now);
            }
            let mut actions = core.handle(event, now);
            let dave = Fetch::UuidOfName("dave".into());
            actions.extend(core.handle(fetched(dave, MOJANG_DAVE), now));
            assert_eq!(profile_reads(&actions), 0, "{name}");
            (core, now, actions)
        };
        let (mut core, now, actions) = ask(typed(&format!("!nextrank {player}")));
        let sent = sends_over_time(&mut core, actions, now);
        assert!(sent.contains(&gc(text)), "{name}: {sent:?}");
        let (_, _, actions) = ask(asked(player));
        assert_eq!(card_text(&answer_card(actions)), text, "{name}");
    }
}

#[test]
fn nextrank_before_the_member_list_or_for_no_player_says_so() {
    let rules = vec![member_start(), rule("Elite", None, Some(300), None)];
    let (mut core, now) = ready_core_with(start(rules));
    let card = answer_card(core.handle(asked("Alex"), now));
    assert_eq!(
        card_text(&card),
        "The bridge has not read the member list yet. Try again in a minute."
    );
    let mut event = slash("nextrank", 8, "t2");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec!["Nobody".into()];
    }
    core.handle(event, now);
    let card = answer_card(core.handle(no_player("nobody"), now));
    assert_eq!(card_text(&card), "No player is named Nobody.");
}

#[test]
fn nextrank_reads_at_most_one_profile_and_saves_its_level_once() {
    let rules = vec![
        member_start(),
        rule("Elite", None, None, Some(200)),
        rule("Officer", None, None, Some(300)),
    ];
    let (mut core, now) = with_guild_data(start(rules));
    let first = answered(&mut core, asked("Alex"), 18_850, now);
    let again = core.handle(asked("Alex"), now + Duration::from_secs(60));
    let saves = |actions: &[Action]| {
        (actions.iter())
            .filter(|action| matches!(action, Action::Save(Part::SkyBlockLevels(_))))
            .count()
    };
    assert_eq!((profile_reads(&first), saves(&first)), (1, 1));
    assert_eq!((profile_reads(&again), saves(&again)), (0, 0));
    assert_eq!(answer_card(first), answer_card(again));
    let rules = vec![member_start(), rule("Elite", None, Some(300), None)];
    let (mut core, now) = with_guild_data(start(rules));
    assert_eq!(profile_reads(&core.handle(asked("Alex"), now)), 0);
}

#[test]
fn a_level_from_a_kept_answer_is_saved_with_the_time_of_the_read() {
    let rules = vec![member_start(), rule("Elite", None, None, Some(200))];
    let (mut core, now) = with_guild_data(start(rules));
    answered(&mut core, typed("!level Alex"), 18_850, now);
    let two_hours = Duration::from_secs(7200);
    let actions = core.handle(asked("Alex"), now + two_hours);
    let saved = actions.iter().find_map(|action| match action {
        Action::Save(Part::SkyBlockLevels(changes)) => Some(&changes.written),
        _ => None,
    });
    let level = SkyBlockLevel {
        uuid: ALEX,
        level: 188,
        // The setup of the core takes 4 seconds.
        at: wall(4),
    };
    assert_eq!(saved, Some(&vec![level]));
}

#[test]
fn a_member_who_leaves_during_the_lookup_gets_no_next_rank_and_no_kept_level() {
    let rules = vec![member_start(), rule("Elite", None, None, Some(200))];
    let (mut core, now) = with_guild_data(start(rules));
    core.handle(asked("Alex"), now);
    core.handle(line("[MVP+] Alex left the guild!"), now);
    let profile = profile(ALEX, 18_850);
    let actions = core.handle(fetched(Fetch::Profiles(ALEX), &profile), now);
    let kept = |action: &Action| matches!(action, Action::Save(Part::SkyBlockLevels(_)));
    assert!(!actions.iter().any(kept), "{actions:?}");
    assert_eq!(card_text(&answer_card(actions)), "Alex isn't in the guild.");
}

#[test]
fn the_card_escapes_the_name_and_the_game_line_does_not() {
    let start = || {
        let (settings, kept) = start(vec![member_start(), rule("Elite", None, Some(300), None)]);
        let player_names = seen_members(&[(ALEX, "_Alex_", LONG_AGO)]).player_names;
        let list = list_of(vec![
            line("                             -- Guild Master --"),
            listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
            line("                             -- Elite --"),
            line("                             -- Member --"),
            listed("[MVP+] _Alex_ ●  ", &[false]),
        ]);
        let kept = Kept {
            player_names,
            ..kept
        };
        let (mut core, now) = ready_core_with((settings, kept));
        feed(&mut core, list, now);
        all_permissions(&mut core, now);
        let now = guild_info_answered(&mut core, now);
        core.handle(line("[MVP+] _Alex_ was demoted from Elite to Member"), now);
        (core, now)
    };
    let (mut core, now) = start();
    let actions = core.handle(line("Guild > [MVP+] _Alex_ [Member]: !nextrank"), now);
    let sent = sends_over_time(&mut core, actions, now);
    let text = "gc _Alex_ was demoted, so the officers decide on their next rank.";
    assert!(sent.contains(&Action::SendInGame(text.into())), "{sent:?}");
    let (mut core, now) = start();
    let card = answer_card(core.handle(asked("_Alex_"), now));
    assert_eq!(
        card_text(&card),
        r"\_Alex\_ was demoted, so the officers decide on their next rank."
    );
}

// The longest name, ranks of 16 letters, and conditions as high as the page takes them.
#[test]
fn the_longest_answer_fits_into_one_game_line() {
    let (name, next, top) = ("Abcdefghijklmnop", "Bcdefghijklmnopq", "Cdefghijklmnopqr");
    let rules = vec![
        member_start(),
        rule(next, Some(u32::MAX), Some(u32::MAX), Some(u32::MAX)),
        rule(top, None, Some(200), None),
    ];
    let (settings, kept) = start(rules);
    let kept = Kept {
        player_names: seen_members(&[
            (ALEX, name, LONG_AGO),
            (CARL, "Carl", LONG_AGO),
            (STEVE, "Steve", LONG_AGO),
        ])
        .player_names,
        ..kept
    };
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(&format!("                             -- {top} --")),
        listed("[VIP] Steve ●  ", &[false]),
        line(&format!("                             -- {next} --")),
        listed("[MVP] Carl ●  ", &[false]),
        line("                             -- Member --"),
        listed(&format!("[MVP+] {name} ●  "), &[false]),
    ]);
    let (mut core, now) = ready_core_with((settings, kept));
    feed(&mut core, list, now);
    all_permissions(&mut core, now);
    let now = guild_info_answered(&mut core, now);
    let data = guild_with(&[(BRIDGE_ACCOUNT, 0), (ALEX, 9_999_999)]);
    card_reads_guild(&mut core, fetched(Fetch::Guild(BRIDGE_ACCOUNT), &data), now);
    let typed = format!("Guild > [MVP+] {name} [Member]: !nextrank");
    let mut actions = core.handle(line(&typed), now);
    let failed = fetched_with_limit(Fetch::Profiles(ALEX), 500, "", None);
    actions.extend(core.handle(failed, now));
    let whole = "gc Abcdefghijklmnop's next rank is Bcdefghijklmnopq, with SkyBlock level unknown of 4,294,967,295, 231 of 4,294,967,295 days in the guild and 9,999,999 of 4,294,967,295 guild experience in 7 days. They get Cdefghijklmnopqr now.";
    assert!(whole.len() <= 255);
    let sent = sends_over_time(&mut core, actions, now);
    assert!(sent.contains(&Action::SendInGame(whole.into())), "{sent:?}");
}

#[test]
fn nextrank_while_automatic_ranks_are_off_asks_a_member_without_a_link_for_no_name() {
    let (mut core, now) = ready_core();
    let text = "Officers give the ranks in this guild.";
    assert_eq!(
        core.handle(asked(""), now),
        [reply("t1", answer("Next rank", text, GREEN), false)]
    );
}
