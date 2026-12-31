// The automatic ranks of a member whose listed name no player has. The bridge has no UUID for the
// name until the list shows the new one, so a run leaves the member out and judges the others.
use super::answer_style::and_list;
use super::auto_ranks::Judgement;
use super::cards::{YELLOW, alert};
use super::shown_name::ShownName;
use super::sync_runs::first_named;
use super::{Action, AlertKind, Core};

fn no_player_has(names: usize) -> &'static str {
    match names {
        1 => "no player has that name",
        _ => "no player has those names",
    }
}

// For a preview, whose text has a limit.
pub(super) fn left_out_line(judgement: &Judgement) -> Option<String> {
    let names: Vec<String> = (judgement.left_out.iter())
        .map(ToString::to_string)
        .collect();
    let why = no_player_has(names.len());
    (!names.is_empty()).then(|| {
        format!(
            "-# The run leaves out {}, because {why}.",
            first_named(names)
        )
    })
}

impl Core {
    // One alert for each name, until a run no longer leaves it out.
    pub(super) fn names_left_out(&mut self, left_out: &[ShownName]) -> Option<Action> {
        let names = left_out.iter().map(ShownName::sort_key).collect();
        let alerted = std::mem::replace(&mut self.auto_ranks.left_out, names);
        let new: Vec<String> = (left_out.iter())
            .filter(|name| !alerted.contains(&name.sort_key()))
            .map(ToString::to_string)
            .collect();
        let whose = match new.len() {
            0 => return None,
            1 => "the member's",
            _ => "each member's",
        };
        let text = format!(
            "Automatic ranks left out {}, because {}. Hypixel shows a new name after {whose} next \
             login.",
            and_list(&new),
            no_player_has(new.len())
        );
        Some(Action::alert(
            AlertKind::AutoRanksLeftOut,
            alert(text, YELLOW),
        ))
    }
}
