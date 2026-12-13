use std::time::Instant;

use super::commands;
use super::commands::level::{level_embed, level_line};
use super::embeds::{RED, alert};
use super::lookups::Outcome;
use super::{Action, Caller, Core, Requester, Response};

impl Core {
    pub(super) fn start_level(
        &mut self,
        argument: Option<String>,
        caller: Caller,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        // Only a prefix command from Discord can name no player, as a slash command requires one.
        let player = match (argument, caller) {
            (Some(player), _) | (None, Caller::Game(player)) => player,
            (None, Caller::Discord(_)) => {
                let text = format!(
                    "Name a player, for example {}level PolarBlunk.",
                    self.settings.command_prefix
                );
                return self.level_failure(requester, text, now);
            }
        };
        if !self.settings.lookups {
            let text = "Lookups are not configured on this bridge.";
            return self.level_failure(requester, text.into(), now);
        }
        let mut actions = Vec::new();
        if let Requester::Slash(interaction, _) = &requester {
            actions.push(Action::Respond {
                interaction: interaction.clone(),
                response: Response::Deferred { ephemeral: false },
            });
        }
        let outcomes = self.lookups.start(player, Some(requester), None, now);
        actions.extend(self.lookup_outcomes(outcomes, now));
        actions
    }

    fn level_failure(&mut self, requester: Requester, text: String, now: Instant) -> Vec<Action> {
        match requester {
            Requester::Game(chat) => self.reply_in_game(chat, text, now),
            Requester::Slash(interaction, chat) => {
                let embed = commands::failure_embed(commands::level::LEVEL.title, &text);
                self.answer_in_game(chat, text);
                vec![Action::Respond {
                    interaction,
                    response: Response::Embed {
                        embed,
                        ephemeral: false,
                    },
                }]
            }
        }
    }

    // The answer comes back to lookup_outcomes as Outcome::Uuid, with the name.
    pub(super) fn resolve_uuid(&mut self, player: &str, now: Instant) -> Vec<Action> {
        let outcomes = self.lookups.uuid(player.into(), now);
        self.lookup_outcomes(outcomes, now)
    }

    // A slash lookup is always deferred, so its answer edits the first response.
    pub(super) fn lookup_outcomes(&mut self, outcomes: Vec<Outcome>, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for outcome in outcomes {
            match outcome {
                Outcome::Fetch(fetch) => actions.push(Action::Fetch(fetch)),
                // Each part that waits for a UUID looks for the name that it asked about.
                Outcome::Uuid { asked, found } => {
                    actions.extend(self.bans_uuid_found(&asked, &found, now));
                }
                Outcome::Alert(text) => actions.push(Action::alert(alert(text, RED))),
                Outcome::Linked(waiter) => actions.extend(self.linked_by_profile(waiter)),
                Outcome::Named(waiter, named) => {
                    actions.extend(self.auto_link_named(waiter.player, named, now));
                }
                Outcome::Answer(waiter, Err(text)) if waiter.link.is_some() => {
                    match waiter.requester {
                        Some(Requester::Slash(interaction, _)) => {
                            actions.push(Action::EditResponse {
                                token: interaction.token,
                                embed: commands::failure_embed(commands::link::LINK.title, &text),
                            });
                        }
                        Some(Requester::Game(_)) => {}
                        None => actions.extend(self.auto_link_failed(now)),
                    }
                }
                Outcome::Answer(waiter, answer) => {
                    let Some(requester) = waiter.requester else {
                        continue;
                    };
                    let text = match &answer {
                        Ok(level) => level_line(level),
                        Err(text) => text.clone(),
                    };
                    actions.extend(match requester {
                        Requester::Game(chat) => self.reply_in_game(chat, text, now),
                        Requester::Slash(interaction, chat) => {
                            self.answer_in_game(chat, text);
                            vec![Action::EditResponse {
                                token: interaction.token,
                                embed: match &answer {
                                    Ok(level) => level_embed(level),
                                    Err(text) => {
                                        commands::failure_embed(commands::level::LEVEL.title, text)
                                    }
                                },
                            }]
                        }
                    })
                }
            }
        }
        actions
    }
}
