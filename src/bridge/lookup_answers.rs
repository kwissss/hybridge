use std::time::Instant;

use super::cards::{RED, alert};
use super::commands::level::{LEVEL, level_answer, skyblock_level};
use super::commands::skyblock::{
    Answer, CATACOMBS, SKILLS, SLAYER, Skill, Slayer, catacombs_answer, skills_answer,
    slayer_answer,
};
use super::commands::{self, Definition, Invocation};
use super::directory::Player;
use super::lookups::{Ask, MemberProfile, Outcome, Purpose};
use super::{Action, Caller, Core, PlayerUuid, Requester, Response};

// What a lookup answers from the selected profile.
pub enum Lookup {
    Level,
    // One skill, or the skill average.
    Skills(Option<&'static Skill>),
    // One class, or Catacombs.
    Catacombs(Option<&'static str>),
    // One slayer, or the levels of all.
    Slayer(Option<&'static Slayer>),
}

impl Lookup {
    fn definition(&self) -> &'static Definition {
        match self {
            Lookup::Level => &LEVEL,
            Lookup::Skills(_) => &SKILLS,
            Lookup::Catacombs(_) => &CATACOMBS,
            Lookup::Slayer(_) => &SLAYER,
        }
    }

    fn answer(&self, profile: &MemberProfile) -> Answer {
        match self {
            Lookup::Level => level_answer(profile),
            Lookup::Skills(skill) => skills_answer(profile, *skill),
            Lookup::Catacombs(class) => catacombs_answer(profile, *class),
            Lookup::Slayer(slayer) => slayer_answer(profile, *slayer),
        }
    }
}

impl Core {
    pub(super) fn start_lookup(
        &mut self,
        lookup: Lookup,
        invocation: Invocation,
        now: Instant,
    ) -> Vec<Action> {
        let argument = invocation.argument();
        let requester = invocation.requester;
        // Only a prefix command from Discord can name no player, as a slash command requires one.
        // In the game, the author's lookup already found the author.
        let player = match (argument, invocation.caller) {
            (Some(player), _) => Err(player),
            (None, Caller::Game(author)) => Ok(author),
            (None, Caller::Discord(_)) => {
                let text = format!(
                    "Name a player, for example {}{} PolarBlunk.",
                    self.settings.command_prefix(),
                    lookup.definition().name
                );
                return self.lookup_failure(lookup.definition(), requester, text, now);
            }
        };
        if !self.settings.lookups() {
            let text = "Lookups need a Hypixel API key. Ask an admin to set one.";
            return self.lookup_failure(lookup.definition(), requester, text.into(), now);
        }
        let mut actions = Vec::new();
        if let Requester::Slash(interaction, _) = &requester {
            actions.push(Action::Respond {
                interaction: interaction.clone(),
                response: Response::Deferred { ephemeral: false },
            });
        }
        let purpose = Purpose::Lookup(lookup);
        actions.extend(match player {
            Ok(author) => {
                let ask = Ask {
                    requester: Some(requester),
                    player: author.name.clone(),
                    purpose,
                };
                let outcomes = self.lookups.uuid_found(ask, Ok(author), now);
                self.lookup_outcomes(outcomes, now)
            }
            Err(player) => self.look_up(player, Some(requester), purpose, now),
        });
        actions
    }

    // A Hypixel fetch goes by UUID, which the player directory finds first.
    pub(super) fn look_up(
        &mut self,
        player: String,
        requester: Option<Requester>,
        purpose: Purpose,
        now: Instant,
    ) -> Vec<Action> {
        let ask = Ask {
            requester,
            player: player.clone(),
            purpose,
        };
        self.lookups.finding.push(&player, ask);
        self.find_uuid(&player, now)
    }

    // The caller found the UUID already, so the lookup asks Hypixel at once.
    pub(super) fn look_up_uuid(
        &mut self,
        player: &str,
        uuid: PlayerUuid,
        purpose: Purpose,
        now: Instant,
    ) -> Vec<Action> {
        let ask = Ask {
            requester: None,
            player: player.into(),
            purpose,
        };
        let name = player.into();
        let outcomes = self.lookups.uuid_found(ask, Ok(Player { uuid, name }), now);
        self.lookup_outcomes(outcomes, now)
    }

    pub(super) fn lookup_failure(
        &mut self,
        definition: &Definition,
        requester: Requester,
        text: String,
        now: Instant,
    ) -> Vec<Action> {
        match requester {
            Requester::Game(chat) => self.reply_in_game(chat, text, now),
            Requester::Slash(interaction, chat) => {
                let card = commands::failure_card(definition.title, &text);
                self.answer_in_game(chat, text);
                vec![Action::Respond {
                    interaction,
                    response: Response::Card(card),
                }]
            }
        }
    }

    // A slash lookup is always deferred, so its answer edits the first response.
    pub(super) fn lookup_outcomes(&mut self, outcomes: Vec<Outcome>, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for outcome in outcomes {
            match outcome {
                Outcome::Fetch(fetch) => actions.extend(self.fetch(fetch, now)),
                Outcome::Alert(text) => actions.push(Action::alert(alert(text, RED))),
                Outcome::Guild(members) => {
                    actions.extend(self.guild_data_read(members, now));
                }
                Outcome::Linked(ask, uuid) => {
                    actions.extend(self.linked_by_profile(ask, uuid));
                }
                Outcome::Named(uuid, named) => {
                    actions.extend(self.auto_link_named(uuid, named, now));
                }
                Outcome::Answer(ask, Err(text)) if matches!(ask.purpose, Purpose::Link(_)) => {
                    match ask.requester {
                        Some(Requester::Slash(interaction, _)) => {
                            actions.push(Action::EditResponse {
                                token: interaction.token,
                                card: commands::failure_card(commands::link::LINK.title, &text),
                            });
                        }
                        Some(Requester::Game(_)) => {}
                        None => actions.extend(self.auto_link_failed(now)),
                    }
                }
                Outcome::Answer(
                    Ask {
                        player,
                        purpose: Purpose::JoinCard(check),
                        ..
                    },
                    answer,
                ) => {
                    let level = answer.map(|profile| skyblock_level(&profile));
                    actions.extend(self.join_request(&player, check, Some(level), now));
                }
                Outcome::Answer(
                    Ask {
                        purpose: Purpose::AutoRank(uuid),
                        ..
                    },
                    answer,
                ) => {
                    let level = answer.ok().map(|profile| skyblock_level(&profile));
                    self.rank_level_found(uuid, level, now);
                }
                Outcome::Answer(
                    Ask {
                        player,
                        purpose: Purpose::AutoAccept(uuid),
                        ..
                    },
                    answer,
                ) => {
                    actions.extend(self.join_level_found(&player, uuid, answer, now));
                }
                Outcome::Answer(ask, profile) => {
                    let (Some(requester), Purpose::Lookup(lookup)) = (ask.requester, ask.purpose)
                    else {
                        continue;
                    };
                    let (text, card) = match profile.and_then(|profile| lookup.answer(&profile)) {
                        Ok(answer) => answer,
                        Err(text) => {
                            let card = commands::failure_card(lookup.definition().title, &text);
                            (text, card)
                        }
                    };
                    actions.extend(match requester {
                        Requester::Game(chat) => self.reply_in_game(chat, text, now),
                        Requester::Slash(interaction, chat) => {
                            self.answer_in_game(chat, text);
                            vec![Action::EditResponse {
                                token: interaction.token,
                                card,
                            }]
                        }
                    })
                }
            }
        }
        actions
    }
}
