use std::time::{Instant, SystemTime};

use super::cards::{GREEN, alert};
use super::discord_text::OutsideText;
use super::forum_feed::{Thread, threads};
use super::hypixel_news::NEW_VERSION;
use super::in_game::GameLine;
use super::links;
use super::{Action, ApiResponse, Chat, Core, Part};

// As for the lists of the status page. The next read, 5 minutes later, makes up for a failed one.
const WARNS_FROM: u32 = 3;

// The posts about new threads in the patch notes section of Hypixel's forum.
pub(super) struct PatchNotes {
    // When the newest handled thread was posted. Kept across a restart, so a thread from while the
    // bridge was down still posts.
    last: Option<SystemTime>,
    failed_in_a_row: u32,
}

impl PatchNotes {
    pub(super) fn new(last: Option<SystemTime>) -> Self {
        Self {
            last,
            failed_in_a_row: 0,
        }
    }
}

impl Core {
    pub(super) fn patch_notes_fetched(
        &mut self,
        result: &Result<ApiResponse, String>,
        now: Instant,
    ) -> Vec<Action> {
        if !self.settings.patch_notes() {
            return vec![];
        }
        let threads = (result.as_ref().ok())
            .filter(|response| response.status == 200)
            .map(|response| threads(&response.body))
            .unwrap_or_default();
        let Some(latest) = threads.iter().map(|thread| thread.posted).max() else {
            return self.patch_notes_unread(result).into_iter().collect();
        };
        self.news.patch_notes.failed_in_a_row = 0;
        let last = self.news.patch_notes.last;
        if last.is_some_and(|last| latest <= last) {
            return vec![];
        }
        self.news.patch_notes.last = Some(latest);
        let mut actions = vec![Action::Save(Part::LastPatchNotes(Some(latest)))];
        let time = self.wall_time(now);
        let mut new: Vec<Thread> = (threads.into_iter())
            .filter(|thread| last.is_some_and(|last| thread.posted > last))
            // Hypixel's clock can be ahead of the bridge's.
            .filter(|thread| {
                (time.duration_since(thread.posted)).map_or(true, |age| age < NEW_VERSION)
            })
            .collect();
        new.sort_by_key(|thread| thread.posted);
        for thread in new {
            actions.extend(self.post_patch_notes(&thread));
        }
        actions
    }

    fn patch_notes_unread(&mut self, result: &Result<ApiResponse, String>) -> Option<Action> {
        let failed = &mut self.news.patch_notes.failed_in_a_row;
        *failed = failed.saturating_add(1);
        let warns = *failed >= WARNS_FROM;
        let status = result.as_ref().ok().map(|response| response.status);
        // The adapter logged a request without an answer, but never as a warning.
        (warns || status.is_some()).then_some(Action::LogUnreadPatchNotes { status, warns })
    }

    fn post_patch_notes(&mut self, thread: &Thread) -> Vec<Action> {
        // From the number, so the feed can't put another address into a post or into guild chat.
        let link = format!("https://hypixel.net/threads/{}/", thread.number);
        let section = format!(
            "### {}\n-# Hypixel forum · [View the thread]({link})",
            OutsideText::from(&thread.title)
        );
        let actions = self.post_news(alert(section, GREEN));
        let line = game_line(&thread.title, &link, self.settings.filtered_words());
        self.answer_in_game(Some(Chat::Guild), line);
        actions
    }
}

// The title and the link, with the title cut so that the link stays whole, also when the line goes
// out again with an ending.
fn game_line(title: &str, link: &str, filtered_words: &[String]) -> String {
    let (title, _) = links::extract_from_message(title, &[]);
    // A longer title does not fit in any case.
    let longest = title.len().min(GameLine::room(Chat::Guild.chat_prefix()));
    let shorter = (1..longest)
        .rev()
        .filter(|end| title.is_char_boundary(*end))
        .map(|end| format!("{}…", title[..end].trim_end()));
    // Pridge shows a line with ": " as a Discord message.
    let line = |title: &str| format!("{title} {link}").trim_start().replace(": ", " - ");
    (std::iter::once(title.clone()).chain(shorter))
        .map(|title| line(&title))
        .find(|line| GameLine::fits_twice(line, filtered_words))
        .unwrap_or_else(|| link.into())
}
