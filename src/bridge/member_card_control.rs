use std::num::NonZeroU64;

use super::panel_pages::{Area, Control};

// A control of the member card. A button and a form name the pick that opened the card, and the
// question's controls name its confirmation, so a card that another pick replaced takes no more.
#[derive(Clone, Copy)]
pub(super) enum CardControl<'a> {
    // The button of an action, by its command's name.
    Act(&'a str, NonZeroU64),
    // The form of an action.
    Run(&'a str, NonZeroU64),
    Confirm(NonZeroU64),
    Cancel(NonZeroU64),
    // The form that asks for the player's name.
    Check(NonZeroU64),
}

impl<'a> CardControl<'a> {
    pub(super) fn parse(action: &'a str) -> Option<Self> {
        let (verb, argument) = action.split_once(':')?;
        let named = |control: fn(&'a str, NonZeroU64) -> Self| {
            let (name, id) = argument.rsplit_once(':')?;
            Some(control(name, id.parse().ok()?))
        };
        let id = argument.parse().ok();
        match verb {
            "act" => named(CardControl::Act),
            "run" => named(CardControl::Run),
            "confirm" => id.map(CardControl::Confirm),
            "cancel" => id.map(CardControl::Cancel),
            "check" => id.map(CardControl::Check),
            _ => None,
        }
    }

    pub(super) fn control(self) -> Control {
        let action = match self {
            CardControl::Act(name, id) => format!("act:{name}:{id}"),
            CardControl::Run(name, id) => format!("run:{name}:{id}"),
            CardControl::Confirm(id) => format!("confirm:{id}"),
            CardControl::Cancel(id) => format!("cancel:{id}"),
            CardControl::Check(id) => format!("check:{id}"),
        };
        Control::Page(Area::Members, action)
    }
}
