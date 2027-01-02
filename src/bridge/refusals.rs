// The answers that say why a command did not run. They have no title.
use std::num::NonZeroU64;

use super::cards::{RED, YELLOW};
use super::commands::Definition;
use super::connection::NOT_CONNECTED;
use super::head_emojis::HEAD_GAP;
use super::marks::Mark;
use super::officer_answers::Refusal;
use super::{Card, Core};

pub(super) const HOURGLASS: &str = "⏳";

// For a use of the command that comes too soon.
pub(super) fn too_soon_card(definition: &Definition) -> Card {
    let text = format!(
        "{HOURGLASS}{HEAD_GAP}Wait a few seconds before you use `/{}` again.",
        definition.name
    );
    Card::new(YELLOW, None, vec![text], Vec::new())
}

impl Core {
    pub(super) fn refusal(&self, refusal: impl Into<Refusal>) -> Card {
        let mut sections = refusal.into().shown;
        if let Some(first) = sections.first_mut() {
            *first = format!("{}{HEAD_GAP}{first}", self.mark(Mark::Error));
        }
        Card::new(RED, None, sections, Vec::new())
    }

    // Each command says in the same way that the bridge has no connection.
    pub(super) fn command_refusal(
        &self,
        definition: &Definition,
        refusal: impl Into<Refusal>,
    ) -> Card {
        let refusal = refusal.into();
        if refusal.logged != NOT_CONNECTED {
            return self.refusal(refusal);
        }
        let mut card = self.refusal(format!(
            "Hybridge isn't connected to Hypixel, so `/{}` didn't run.",
            definition.name
        ));
        let again = "-# Run it again once the bridge is back online.";
        card.sections.push(again.into());
        card
    }

    pub(super) fn level_refusal(
        &self,
        user: NonZeroU64,
        roles: &[NonZeroU64],
        definition: &Definition,
    ) -> Card {
        let command = format!("`/{}`", definition.name);
        self.refusal(self.level_text_of(user, roles, definition, &command))
    }
}
