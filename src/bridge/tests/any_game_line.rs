// Hypixel and other players write the game lines, so the core takes any line without a panic.
use proptest::prelude::*;
use proptest::sample::Index;
use proptest::test_runner::FileFailurePersistence;

use super::join_requests::REQUEST;
use super::queries::INFO;
use super::*;

// Pieces in the shapes of Hypixel's lines, which the strategy mixes with any text.
const PIECES: [&str; 24] = [
    "Guild > ",
    "Officer > ",
    "From ",
    "[VIP] ",
    "[MVP++] ",
    "TIDEWATERRRRRRRR",
    "Steve",
    " [GM]",
    " [Officer]",
    ": ",
    " joined the guild!",
    " left the guild!",
    " was kicked from the guild by ",
    " was promoted from Member to Officer",
    " has muted ",
    " for 1h",
    "-----------------------------------------------------",
    "                             -- Member --",
    " ●  ",
    "Guild Name: ",
    "Total Members: ",
    "Online Members: 99999999999999999999",
    "\n",
    "",
];

fn captured() -> Vec<&'static str> {
    let mut lines = vec![REQUEST, ONLINE_LINE_BACK, ACCOUNT_JOINED];
    lines.extend(ONLINE_LIST);
    lines.extend(GUILD_MASTER);
    lines.extend(INFO);
    lines
}

fn text() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        prop::sample::select(captured()).prop_map(String::from),
        prop::sample::select(PIECES.to_vec()).prop_map(String::from),
        any::<String>(),
    ];
    prop::collection::vec(piece, 1..6).prop_map(|pieces| pieces.concat())
}

// The adapter starts a color run at the start of each piece of text, at a character boundary.
fn chat_line(text: String, starts: Vec<(Index, u32)>) -> Event {
    let boundaries: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let mut colors: Vec<(usize, u32)> = Vec::new();
    if !boundaries.is_empty() {
        for (index, color) in starts {
            colors.push((*index.get(&boundaries), color & 0xFF_FFFF));
        }
    }
    colors.sort_by_key(|&(at, _)| at);
    colors.dedup_by_key(|&mut (at, _)| at);
    Event::ChatLine(ChatText {
        text,
        colors,
        sender: None,
    })
}

fn line_event() -> impl Strategy<Value = Event> {
    (text(), prop::collection::vec(any::<(Index, u32)>(), 0..4))
        .prop_map(|(text, starts)| chat_line(text, starts))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        ..ProptestConfig::with_failure_persistence(
            FileFailurePersistence::WithSource("proptest-regressions"),
        )
    })]

    #[test]
    fn any_game_line_leaves_the_core_running(lines in prop::collection::vec(line_event(), 1..8)) {
        let (mut core, now) = ready_core();
        for (seconds, event) in (0..).zip(lines) {
            core.handle(event, now + Duration::from_secs(seconds));
        }
        core.handle(Event::Tick, now + Duration::from_secs(120));
    }
}
