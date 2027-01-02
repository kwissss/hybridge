// The answers that say why a command did not run. They have no title.
use super::cards::RED;
use super::head_emojis::HEAD_GAP;
use super::marks::Mark;
use super::{Card, Core};

impl Core {
    // The text is Discord text.
    pub(super) fn refusal(&self, text: &str) -> Card {
        let text = format!("{}{HEAD_GAP}{text}", self.mark(Mark::Error));
        Card::new(RED, None, vec![text], Vec::new())
    }
}
