use super::competition_world::{World, november};
use super::*;

const SIGN_UP: &str =
    "-# You need a linked Minecraft account. Run /link first, or type `!comp join` in guild chat.";
const PLANNED_LINE: &str = "Winter Rush starts on 2023-11-16. Whoever gains the most coleweight by the end of 2023-11-18 UTC wins. Sign up with !comp join.";
const STARTED_LINE: &str = "Winter Rush has started. Whoever gains the most coleweight by the end of 2023-11-18 UTC wins. Sign up with !comp join.";
const EVERYONE: [PlayerUuid; 4] = [STEVE, ALEX, BOB, CARL];

fn shown(card: &Card) -> String {
    card.sections.join("\n")
}

fn buttons(card: &Card) -> Vec<(&str, bool)> {
    let buttons = card.buttons.iter();
    buttons
        .map(|button| (button.label, button.disabled))
        .collect()
}

#[test]
fn a_planned_competition_gets_a_card_with_buttons_and_a_line() {
    let mut world = World::new("competition-planned");
    assert_eq!(world.plan("Winter Rush", "2023-11-16", "2023-11-18"), None);
    world.wait(5);
    let [card] = &world.posts[..] else {
        panic!("{:?}", world.posts);
    };
    // Midnight of the 16th, and the end of the 18th.
    assert_eq!(
        shown(card),
        format!(
            "## 🏆 Winter Rush\nWho gains the most coleweight?\n\
             **Starts** · <t:1700092800:F>, <t:1700092800:R>\n**Ends** · <t:1700352000:F>\n\
             Nobody has signed up yet.\n{SIGN_UP}"
        )
    );
    assert_eq!(buttons(card), [("Join", false), ("Leave", false)]);
    assert_eq!(world.lines, [PLANNED_LINE]);
    // A tick later, and a restart later, nothing goes out again.
    world.forget();
    world.go_to(november(15, 6, 0));
    world.start_again();
    world.go_to(november(15, 12, 0));
    assert_eq!(world.posts, []);
    assert_eq!(world.lines, Vec::<String>::new());
    // A stop can lose the edit of a card, so the start edits it again.
    assert_eq!(world.edits.len(), 1);
}

// Winter Rush from the 16th to the 18th, announced on the 14th. Its card is message 101.
fn planned(name: &str) -> World {
    let mut world = World::new(name);
    assert_eq!(world.plan("Winter Rush", "2023-11-16", "2023-11-18"), None);
    world.wait(5);
    world.forget();
    world
}

fn started_card() -> String {
    format!(
        "## 🏆 Winter Rush\nWho gains the most coleweight?\n\
         **Started** · <t:1700092800:F>\n**Ends** · <t:1700352000:F>, <t:1700352000:R>\n\
         Nobody has signed up yet.\n{SIGN_UP}"
    )
}

#[test]
fn the_start_gets_a_new_card_and_a_line_and_reads_every_member() {
    let mut world = planned("competition-start");
    world.go_to(november(15, 23, 59));
    assert_eq!(world.posts, []);
    world.forget();
    world.go_to(november(16, 0, 5));
    let [card] = &world.posts[..] else {
        panic!("{:?}", world.posts);
    };
    assert_eq!(shown(card), started_card());
    assert_eq!(buttons(card), [("Join", false), ("Leave", false)]);
    let [(101, old, false)] = &world.edits[..] else {
        panic!("{:?}", world.edits);
    };
    assert_eq!(
        shown(old),
        "## 🏆 Winter Rush\nThis competition has started. Its new card is below."
    );
    assert_eq!(world.lines, [STARTED_LINE]);
    world.read.sort();
    assert_eq!(world.read, EVERYONE);
    // The round at the start is the daily one, so the next one comes a day later.
    world.forget();
    world.go_to(november(16, 23, 59));
    assert_eq!(world.read, []);
    world.go_to(november(17, 0, 5));
    assert_eq!(world.read.len(), 4);
    assert_eq!(world.posts, []);
}

#[test]
fn a_competition_that_starts_today_gets_one_post_and_one_line() {
    let mut world = World::new("competition-today");
    assert_eq!(world.plan("Winter Rush", "2023-11-14", "2023-11-18"), None);
    world.wait(30);
    let [card] = &world.posts[..] else {
        panic!("{:?}", world.posts);
    };
    assert!(shown(card).contains("**Started** · <t:1699920000:F>"));
    assert_eq!(world.lines, [STARTED_LINE]);
    assert_eq!(world.edits, []);
    // The daily round of today counts for the start.
    assert_eq!(world.read, []);
}

#[test]
fn a_card_that_discord_did_not_take_goes_out_after_a_restart_or_with_new_access() {
    let mut world = World::new("competition-refused");
    world.posts_work = false;
    world.plan("Winter Rush", "2023-11-16", "2023-11-18");
    world.wait(60);
    assert_eq!(world.posts.len(), 1);
    world.forget();
    world.start_again();
    world.wait(60);
    assert_eq!(world.posts.len(), 1);
    world.posts_work = true;
    world.handle(bot_access(BotAccess::default()));
    world.wait(60);
    assert_eq!(world.posts.len(), 2);
    world.start_again();
    world.wait(60);
    assert_eq!(world.posts.len(), 2);
    // The start replaces a card that never went out.
    world.posts_work = false;
    world.go_to(november(16, 1, 0));
    world.forget();
    world.posts_work = true;
    world.start_again();
    world.wait(60);
    let [card] = &world.posts[..] else {
        panic!("{:?}", world.posts);
    };
    assert_eq!(shown(card), started_card());
}

#[test]
fn without_a_guild_channel_the_card_waits() {
    let without = super::coleweight_rounds::leaderboards_on().with_guild_channel(None);
    let mut world = World::with("competition-no-channel", without);
    world.plan("Winter Rush", "2023-11-16", "2023-11-18");
    world.wait(60);
    assert_eq!(world.posts, []);
    assert_eq!(world.lines, [PLANNED_LINE]);
    world.on_page("channels", "set:discord.guild_channel", &["42"]);
    world.wait(5);
    assert_eq!(world.posts.len(), 1);
}

#[test]
fn a_line_that_the_game_did_not_show_before_a_crash_goes_again() {
    let mut world = World::new("competition-line");
    world.chat_works = false;
    world.plan("Winter Rush", "2023-11-16", "2023-11-18");
    world.wait(1);
    assert_eq!(world.lines, [PLANNED_LINE]);
    world.forget();
    world.chat_works = true;
    world.start_again();
    world.wait(60);
    assert_eq!(world.lines, [PLANNED_LINE]);
    assert_eq!(world.posts, []);
    world.forget();
    world.start_again();
    world.wait(60);
    assert_eq!(world.lines, Vec::<String>::new());
}

#[test]
fn a_line_that_waits_at_a_stop_goes_after_the_next_start() {
    let mut world = World::new("competition-stop");
    // The answers of the game hold the queue.
    world.chat_works = false;
    world.handle(discord("Alice", "hello"));
    world.plan("Winter Rush", "2023-11-16", "2023-11-18");
    assert_eq!(world.lines, ["Alice: hello"]);
    world.handle(Event::ShuttingDown(StopReason::Sigterm));
    world.forget();
    world.chat_works = true;
    world.start_again();
    world.wait(60);
    assert_eq!(world.lines, [PLANNED_LINE]);
}

#[test]
fn a_muted_account_says_the_line_after_the_mute() {
    let mut world = World::new("competition-muted");
    world.handle(line("Your mute will expire in 5m 0s"));
    world.plan("Winter Rush", "2023-11-16", "2023-11-18");
    world.wait(60);
    assert_eq!(world.posts.len(), 1);
    assert_eq!(world.lines, Vec::<String>::new());
    world.wait(600);
    assert_eq!(world.lines, [PLANNED_LINE]);
}

// The daily reads come at 0:05, and the start of the 24th brings the next ones 5 minutes early.
// The gain of the reads of the 17th lies in the day before the last 7 days, but for 5 minutes.
#[test]
fn a_round_at_a_start_adds_no_day_to_the_gain_of_the_last_7_days() {
    let mut world = World::new("competition-week-early");
    world.down_until(november(16, 0, 5));
    world.go_to(november(16, 12, 0));
    world.weigh(&[(ALEX, 110.0)]);
    world.go_to(november(17, 12, 0));
    world.weigh(&[(ALEX, 111.0)]);
    assert_eq!(world.plan("Winter Rush", "2023-11-24", "2023-11-24"), None);
    world.go_to(november(23, 12, 0));
    let line = world.in_game("Bob", "!cw week");
    assert_eq!(line, "Top coleweight (7d), #1 Alex +11");
    world.go_to(november(24, 0, 4));
    let line = world.in_game("Bob", "!cw week");
    assert_eq!(line, "Top coleweight (7d), #1 Alex +1");
}

// The daily reads come at 22:13, so most of the day before those of the 16th lies in the last 7
// days at the start of the 23rd.
#[test]
fn a_round_at_a_start_keeps_a_day_that_lies_mostly_in_the_last_7_days() {
    let mut world = World::new("competition-week-late");
    world.go_to(november(16, 12, 0));
    world.weigh(&[(ALEX, 110.0)]);
    world.go_to(november(17, 12, 0));
    world.weigh(&[(ALEX, 111.0)]);
    assert_eq!(world.plan("Winter Rush", "2023-11-23", "2023-11-23"), None);
    world.go_to(november(23, 0, 5));
    let line = world.in_game("Bob", "!cw week");
    assert_eq!(line, "Top coleweight (7d), #1 Alex +11");
}
