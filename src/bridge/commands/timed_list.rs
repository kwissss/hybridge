use crate::bridge::bold::on_discord;
use crate::bridge::lookup_answers::MemberProfile;
use crate::bridge::{CommandAnswer, Settings};

// An entry as the line in the game shows it, and as the bridge channel does.
pub(super) struct Entry {
    pub line: String,
    pub post: String,
}

// The head and then the entries. The game gets as many as fit, and the bridge channel all of them.
pub(super) fn timed_list(
    profile: &MemberProfile,
    head: &str,
    entries: &[Entry],
    settings: &Settings,
) -> CommandAnswer {
    let lines: Vec<&str> = entries.iter().map(|entry| entry.line.as_str()).collect();
    let line = |shown: usize| {
        let mut line = format!("{head}, {}", lines[..shown].join(", "));
        if shown < lines.len() {
            line.push_str(&format!(", and {} more", lines.len() - shown));
        }
        line
    };
    let fitting = (1..=lines.len())
        .rev()
        .map(line)
        .find(|line| profile.line_fits(line, settings))
        .unwrap_or_else(|| line(1));
    let posts: Vec<&str> = entries.iter().map(|entry| entry.post.as_str()).collect();
    let post = format!("{}\n{}", on_discord(head), posts.join("\n"));
    CommandAnswer::in_game(fitting).posted_as(post)
}
