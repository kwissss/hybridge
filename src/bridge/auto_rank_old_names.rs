// The automatic ranks of a member whose listed name no player has. The bridge has no UUID for the
// name until the list shows the new one, so a run leaves the member out and judges the others.
use super::auto_ranks::Judgement;
use super::cards::YELLOW;
use super::log_entry::LogEntry;
use super::shown_name::ShownName;
use super::sync_runs::first_named;
use super::{Action, AlertKind, Core, Mark};

// For a preview, whose text has a limit.
pub(super) fn left_out_line(judgement: &Judgement) -> Option<String> {
    let names: Vec<String> = (judgement.left_out.iter())
        .map(ToString::to_string)
        .collect();
    let why = match names.len() {
        1 => "no player has that name",
        _ => "no player has those names",
    };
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
        let reason = match new.len() {
            0 => return None,
            1 => "No player has that name.",
            _ => "No player has those names.",
        };
        let entry = LogEntry::new(
            Mark::PageAutoRanks,
            "Automatic ranks left out members",
            YELLOW,
        )
        .fact("Members", new.join(", "))
        .fact("Reason", reason)
        .fact(
            "Effect",
            "They keep their rank until Hypixel shows their new name, after their next login.",
        );
        Some(Action::alert(AlertKind::AutoRanksLeftOut, entry))
    }
}
