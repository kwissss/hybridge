use super::in_game::{GameLine, repeat_signs};
use super::queued_line::Line;

// Hypixel takes an ending of one sign for said after one line, and it compares a line with
// about the last three.
const REPEAT_SIGNS: [&str; 3] = [".", ",", "'"];

// Each repeated line gets the next sign, so the next one is no repeat either.
#[derive(Default)]
pub(super) struct RepeatEndings {
    marks: usize,
}

impl RepeatEndings {
    // None for a part of a message that has no room for the ending, because no text of a member
    // is cut for it.
    pub(super) fn with_ending(&mut self, line: &Line) -> Option<GameLine> {
        let sign = REPEAT_SIGNS[self.marks % REPEAT_SIGNS.len()];
        let length = line.text.text_after(line.kind).chars().count();
        let ending = format!(" {}", sign.repeat(repeat_signs(length)));
        let with_ending = match line.origin {
            Some(_) => line.text.with_ending_in_part(&ending)?,
            None => line.text.with_mark(&ending),
        };
        self.marks += 1;
        Some(with_ending)
    }
}
