use std::time::Instant;

use super::commands;
use super::commands::level::{level_embed, level_line};
use super::embeds::{RED, alert};
use super::lookups::{Outcome, Purpose, UuidUse, Waiter};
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

    // On success, the player is Mojang's spelling of the name.
    fn uuid_found(
        &mut self,
        purpose: UuidUse,
        player: String,
        uuid: Result<String, String>,
        now: Instant,
    ) -> Vec<Action> {
        match (purpose, uuid) {
            (UuidUse::Seen(at), Ok(uuid)) => self.seen_found(player, uuid, at),
            (UuidUse::Left { at, kick }, Ok(uuid)) => {
                let mut actions = self.left_found(uuid.clone());
                actions.extend(self.departed(uuid, player, at, kick));
                actions
            }
            (UuidUse::Listed, uuid) => self.listed_found(player, uuid),
            // Mojang cannot always name a player, and last seen times and join dates do without them.
            (UuidUse::Seen(_) | UuidUse::Left { .. } | UuidUse::JoinDate(_), Err(_)) => vec![],
            (UuidUse::JoinDate(at), Ok(uuid)) => self.joined_on(&uuid, at),
            (UuidUse::Ban(request), uuid) => self.ban_found(request, &player, uuid, now),
            (
                UuidUse::Unban {
                    officer,
                    interaction,
                },
                uuid,
            ) => self.unban_found(officer, interaction.token, &player, uuid),
            (UuidUse::JoinRequest, uuid) => self.join_request_checked(&player, uuid, now),
            (UuidUse::Joined(at), uuid) => self.join_checked(&player, uuid, at, now),
            (UuidUse::Offer(member), Ok(uuid)) => self.offer_uuid_found(member, uuid, now),
            // The offer holder is then found by name.
            (UuidUse::Offer(_), Err(_)) => vec![],
        }
    }

    // A slash lookup is always deferred, so its answer edits the first response.
    pub(super) fn lookup_outcomes(&mut self, outcomes: Vec<Outcome>, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for outcome in outcomes {
            match outcome {
                Outcome::Fetch(fetch) => actions.push(Action::Fetch(fetch)),
                Outcome::Uuid {
                    purpose,
                    player,
                    uuid,
                } => actions.extend(self.uuid_found(purpose, player, uuid, now)),
                Outcome::Alert(text) => actions.push(Action::alert(alert(text, RED))),
                Outcome::Guild(members) => actions.extend(self.members_guild_read(members)),
                Outcome::Linked(waiter) => actions.extend(self.linked_by_profile(waiter)),
                Outcome::Named(waiter, named) => {
                    actions.extend(self.auto_link_named(waiter.player, named, now));
                }
                Outcome::Answer(waiter, Err(text))
                    if matches!(waiter.purpose, Purpose::Link(_)) =>
                {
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
                Outcome::Answer(
                    Waiter {
                        player,
                        purpose: Purpose::JoinCard(check),
                        ..
                    },
                    answer,
                ) => {
                    let level = answer.map(|level| level.experience / 100);
                    actions.extend(self.join_request(&player, check, Some(level), now));
                }
                Outcome::Answer(waiter, answer)
                    if matches!(waiter.purpose, Purpose::AutoAccept) =>
                {
                    actions.extend(self.join_level_found(&waiter.player, answer, now));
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
