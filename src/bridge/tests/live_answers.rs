// An answer whose text in the bridge channel has live times and line breaks, beside its line in the
// game.
use super::board_lines::running;
use super::competition_standings::signed_up;
use super::competition_world::{World, november};
use super::skyblock_events::ELECTION;
use super::*;

// The last line that the game gets, and the last text in the bridge channel.
pub(super) fn told(actions: Vec<Action>) -> (String, String) {
    let mut line = String::new();
    let mut post = String::new();
    for action in actions {
        match action {
            Action::SendInGame(sent) => line = sent,
            Action::PostChat(ChatPost {
                lines: RelayedLines::Card(card),
                ..
            }) => post = card.sections[1..].join("\n"),
            _ => {}
        }
    }
    (line, post)
}

// The same command from a player in the game and from a member with the prefix.
pub(super) fn from_both(command: &str) -> [Event; 2] {
    [
        line(&format!("Guild > [VIP] Steve [Member]: {command}")),
        discord("Alice", command),
    ]
}

fn mayor(filtered: &[&str], election: &str, asks: Event) -> (String, String) {
    let words = filtered.iter().map(|word| word.to_string()).collect();
    let start = settings().with_filtered_words(words);
    let (mut core, now) = settled_core_with((start, knows_steve()));
    let mut actions = core.handle(asks, now);
    actions.extend(core.handle(fetched(Fetch::Election, election), now));
    told(shown_over_time(&mut core, actions, now))
}

// Hypixel's chat changes "EZPZ", and a changed line shows as it is.
fn paul() -> String {
    ELECTION.replace("EZPZ", "Prospection")
}

#[test]
fn the_mayor_and_the_minister_show_on_a_line_each_in_the_bridge_channel() {
    for asks in from_both("!mayor") {
        let (line, post) = mayor(&[], &paul(), asks);
        assert_eq!(
            line,
            "gc Mayor Paul with Marauder, Prospection, and Benediction, minister Diana with \
             Mythological Ritual."
        );
        assert_eq!(
            post,
            "Mayor **Paul** with Marauder, Prospection, and Benediction\n\
             Minister **Diana** with Mythological Ritual"
        );
    }
}

#[test]
fn a_line_that_the_game_gets_changed_shows_in_the_bridge_channel_as_changed() {
    let rewritten = "Mayor Paul with Marauder, EZP_Z, and Benediction, minister Diana with \
                     Mythological Ritual.";
    let escaped = rewritten.replace('_', "\\_");
    let long = ELECTION.replace("EZPZ", &"a".repeat(300));
    let cut = format!("Mayor Paul with Marauder, {}…", "a".repeat(223));
    let censored = "Mayor Paul with Marauder, Prospection, and Benediction, minister [censored] \
                    with Mythological Ritual.";
    for (row, filtered, election, game, discord) in [
        ("a filtered word", "diana", paul(), censored, censored),
        (
            "a rewrite for Hypixel",
            "badword",
            ELECTION.into(),
            rewritten,
            &escaped,
        ),
        ("the length limit", "badword", long, &cut, &cut),
    ] {
        for asks in from_both("!mayor") {
            let (line, post) = mayor(&[filtered], &election, asks);
            assert_eq!(line, format!("gc {game}"), "{row}");
            assert_eq!(post, discord, "{row}");
        }
    }
}

// What a competition command brings into the game and into the bridge channel.
fn competition(world: &mut World, asks: Event) -> (String, String) {
    world.wait(10);
    let actions = world.handle(asks);
    world.others = actions;
    world.wait(5);
    let line = world.lines.pop().expect("an answer");
    let (_, post) = told(std::mem::take(&mut world.others));
    (line, post)
}

// 1700092800 is the start of Winter Rush on 2023-11-16, and 1700352000 its end after 2023-11-18.
#[test]
fn a_competition_shows_its_start_or_its_end_as_a_live_time_in_the_bridge_channel() {
    let shown = |world: &mut World, line: &str, post: &str| {
        for asks in from_both("!comp") {
            assert_eq!(competition(world, asks), (line.into(), post.into()));
        }
    };
    let mut world = signed_up("live-times", &[]);
    shown(
        &mut world,
        "Winter Rush starts in 11h 59m. Nobody has signed up yet. Sign up with !comp join.",
        "**Winter Rush** starts <t:1700092800:R>. Nobody has signed up yet. Sign up with !comp join.",
    );
    world.go_to(november(16, 0, 10));
    shown(
        &mut world,
        "Nobody has signed up for Winter Rush yet. It ends in 2d 23h. Sign up with !comp join.",
        "Nobody has signed up for Winter Rush yet. It ends <t:1700352000:R>. Sign up with !comp join.",
    );
    world.in_game("Alex", "!comp join");
    world.in_game("Bob", "!comp join");
    shown(
        &mut world,
        "Nobody who signed up for Winter Rush has gained coleweight yet. It ends in 2d 23h.",
        "Nobody who signed up for Winter Rush has gained coleweight yet. It ends <t:1700352000:R>.",
    );
    world.weigh(&[(ALEX, 102.0), (BOB, 105.5)]);
    world.go_to(november(17, 0, 10));
    shown(
        &mut world,
        "Winter Rush, #1 Bob +5.5, #2 Alex +2, ends in 1d 23h",
        "Winter Rush, #1 **Bob** +5.5, #2 **Alex** +2, ends <t:1700352000:R>",
    );
    // The result has no time to come, so the bridge channel shows its line.
    world.go_to(november(19, 0, 10));
    shown(
        &mut world,
        "Winter Rush is over, #1 Bob +5.5, #2 Alex +2",
        "Winter Rush is over, #1 **Bob** +5.5, #2 **Alex** +2",
    );
}

// The account of the member with ID 7 is linked to Alex.
#[test]
fn a_sign_up_shows_the_start_or_the_end_as_a_live_time_in_the_bridge_channel() {
    let mut world = signed_up("live-sign-ups", &[]);
    let joins = |player: &str| line(&format!("Guild > [VIP] {player} [Member]: !comp join"));
    assert_eq!(
        competition(&mut world, joins("Bob")),
        (
            "Bob signed up for Winter Rush. It starts in 11h 59m.".into(),
            "Bob signed up for Winter Rush. It starts <t:1700092800:R>.".into()
        )
    );
    world.go_to(november(16, 0, 10));
    assert_eq!(
        competition(&mut world, joins("Carl")),
        (
            "Carl signed up for Winter Rush. It ends in 2d 23h.".into(),
            "Carl signed up for Winter Rush. It ends <t:1700352000:R>.".into()
        )
    );
    let prefix = super::lookups::prefix_from(7, "!comp join");
    assert_eq!(
        competition(&mut world, prefix),
        (
            "Alex signed up for Winter Rush. It ends in 2d 23h.".into(),
            "Alex signed up for Winter Rush. It ends <t:1700352000:R>.".into()
        )
    );
}

#[test]
fn names_with_markdown_stay_escaped_beside_a_live_time() {
    let (mut core, now) = running("Winter *Rush*");
    let actions = core.handle(line("Guild > WWWWWWWWWWWWW_13: !comp"), now);
    let (sent, post) = told(shown_over_time(&mut core, actions, now));
    assert!(
        sent.starts_with("gc Winter *Rush*, #1 WWWWWWWWWWWWW_13 +"),
        "{sent}"
    );
    assert!(
        post.starts_with("Winter \\*Rush\\*, #1 **WWWWWWWWWWWWW\\_13** +"),
        "{post}"
    );
    assert!(post.ends_with(", ends <t:1702512000:R>"), "{post}");
}

// Only the live time has the number of its second.
#[test]
fn a_filtered_phrase_that_only_the_text_for_discord_holds_does_not_reach_it() {
    let line = "Winter Rush starts in 11h 59m. Nobody has signed up yet. Sign up with !comp join.";
    let own = "**Winter Rush** starts <t:1700092800:R>. Nobody has signed up yet. Sign up with \
               !comp join.";
    let instead = "**Winter Rush** starts in **11h 59m**. Nobody has signed up yet. Sign up with \
                   !comp join.";
    for (filtered, post) in [("badword", own), ("1700092800", instead)] {
        let start =
            super::coleweight_rounds::leaderboards_on().with_filtered_words(vec![filtered.into()]);
        let mut world = World::with(&format!("live-filter-{filtered}"), start);
        world.plan("Winter Rush", "2023-11-16", "2023-11-18");
        world.go_to(november(15, 12, 0));
        for asks in from_both("!comp") {
            let shown = competition(&mut world, asks);
            assert_eq!(shown, (line.into(), post.into()), "{filtered}");
        }
    }
}

// The bridge channel has room for the whole note, also when the line in the game has none.
#[test]
fn the_result_of_a_competition_ends_with_the_whole_note_in_the_bridge_channel() {
    let note =
        "\n-# Hybridge couldn't read 125 members at the end, so their last good reads count.";
    let longest = "🎄".repeat(40);
    let (one, no_gain) = (
        "#1 WWWWWWWWWWWWW_13 +130,003.25",
        "Nobody who signed up gained coleweight.",
    );
    let result = |name: &str, gain: fn(u32) -> f64| {
        let (mut core, now) = board_lines::ended(name, gain, 125);
        let actions = core.handle(line("Guild > WWWWWWWWWWWWW_13: !comp"), now);
        told(shown_over_time(&mut core, actions, now))
    };
    assert_eq!(
        result("Winter Rush", board_lines::high),
        (
            format!(
                "gc Winter Rush is over, {one}, #2 WWWWWWWWWWWWW_12 +120,003, \
                 #3 WWWWWWWWWWWWW_11 +110,002.75. Hybridge couldn't read 125 members at the end."
            ),
            format!(
                "Winter Rush is over, #1 **WWWWWWWWWWWWW\\_13** +130,003.25, \
                 #2 **WWWWWWWWWWWWW\\_12** +120,003, #3 **WWWWWWWWWWWWW\\_11** +110,002.75{note}"
            )
        )
    );
    assert_eq!(
        result(&longest, board_lines::high),
        (
            format!("gc {longest} is over, {one}"),
            format!("{longest} is over, #1 **WWWWWWWWWWWWW\\_13** +130,003.25{note}")
        )
    );
    assert_eq!(
        result(&longest, |_| 0.0),
        (
            format!("gc {longest} is over. {no_gain}"),
            format!("{longest} is over. {no_gain}{note}")
        )
    );
}

// A cut name is the same in both, and the card has room for the whole one.
#[test]
fn a_long_competition_name_is_cut_in_the_bridge_channel_as_in_the_game_but_not_on_the_card() {
    let trees = |count: usize| "🎄".repeat(count);
    let mut world = World::new("live-long-name");
    let name = trees(40);
    let plan = [&name, "2023-11-16", "2023-11-18", "2023-11-16"];
    world.on_page("competitions", "competitions:save", &plan);
    world.in_game("Alex", "!comp join");
    let [asks, _] = from_both("!comp");
    let cut = trees(32);
    let hint = "1 member has signed up. Sign up with !comp join by the end of 2023-11-16 UTC.";
    assert_eq!(
        competition(&mut world, asks),
        (
            format!("{cut}… starts in 1d 1h. {hint}"),
            format!("**{cut}…** starts <t:1700092800:R>. {hint}")
        )
    );
    world.go_to(november(17, 1, 0));
    // Member 7 is Alex.
    assert_eq!(
        world.on_discord("leave"),
        format!(
            "**Competition**\nAlex is no longer signed up for {name}, and can't sign up again, \
             because sign-ups are closed."
        )
    );
}
