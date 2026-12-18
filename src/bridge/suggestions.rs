use super::commands::{self, Kind};
use super::{Action, Autocomplete, Core, Response};

// Discord shows no more than 25 suggestions.
const MAX_SUGGESTIONS: usize = 25;

impl Core {
    pub(super) fn suggest(&mut self, request: Autocomplete) -> Vec<Action> {
        let guild_member = commands::find(&request.command)
            .and_then(|definition| {
                definition
                    .arguments
                    .iter()
                    .find(|argument| argument.name == request.option)
            })
            .is_some_and(|argument| argument.kind == Kind::GuildMember);
        let names = if guild_member {
            self.want_roster();
            let names = self
                .member_names()
                .into_iter()
                .filter(|name| !self.bridge_account.is(name));
            matching(names, &request.typed)
        } else {
            Vec::new()
        };
        vec![Action::Respond {
            interaction: request.interaction,
            response: Response::Suggestions(names),
        }]
    }
}

// Names that start with the typed text come first, then names that contain it elsewhere.
fn matching<'a>(names: impl Iterator<Item = &'a str>, typed: &str) -> Vec<String> {
    let typed = typed.to_ascii_lowercase();
    let mut found: Vec<(bool, String, &str)> = names
        .filter_map(|name| {
            let lower = name.to_ascii_lowercase();
            let at = lower.find(&typed)?;
            Some((at > 0, lower, name))
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .take(MAX_SUGGESTIONS)
        .map(|(_, _, name)| name.to_string())
        .collect()
}
