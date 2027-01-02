// The answers that say why a command did not run. They have no title.
use super::cards::RED;
use super::head_emojis::HEAD_GAP;
use super::marks::Mark;
use super::officer_answers::Refusal;
use super::{Card, Core};

impl Core {
    pub(super) fn refusal(&self, refusal: impl Into<Refusal>) -> Card {
        let mut sections = refusal.into().shown;
        if let Some(first) = sections.first_mut() {
            *first = format!("{}{HEAD_GAP}{first}", self.mark(Mark::Error));
        }
        Card::new(RED, None, sections, Vec::new())
    }
}
