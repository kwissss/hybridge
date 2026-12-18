use std::time::Instant;

use super::commands::level::{LEVEL, level_answer, skyblock_level};
use super::commands::skyblock::{
    Answer, CATACOMBS, SKILLS, SLAYER, Skill, Slayer, catacombs_answer, skills_answer,
    slayer_answer,
};
use super::commands::{self, Definition};
use super::embeds::{RED, alert};
use super::lookups::{Ask, MemberProfile, Outcome, Purpose};
use super::{Action, Caller, Core, Requester, Response};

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
                    "Name a player, for example {}{} PolarBlunk.",
                    self.settings.command_prefix(),
                    lookup.definition().name
                );
                return self.lookup_failure(lookup.definition(), requester, text, now);
            }
        };
        if !self.settings.lookups() {
            let text = "Lookups are not configured on this bridge.";
            return self.lookup_failure(lookup.definition(), requester, text.into(), now);
        }
        let mut actions = Vec::new();
        if let Requester::Slash(interaction, _) = &requester {
            actions.push(Action::Respond {
                interaction: interaction.clone(),
                response: Response::Deferred { ephemeral: false },
            });
        }
        actions.extend(self.look_up(player, Some(requester), Purpose::Lookup(lookup), now));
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
                let embed = commands::failure_embed(definition.title, &text);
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

    // A slash lookup is always deferred, so its answer edits the first response.
    pub(super) fn lookup_outcomes(&mut self, outcomes: Vec<Outcome>, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for outcome in outcomes {
            match outcome {
                Outcome::Fetch(fetch) => actions.extend(self.fetch(fetch, now)),
                Outcome::Alert(text) => actions.push(Action::alert(alert(text, RED))),
                Outcome::Guild(members) => {
                    actions.extend(self.members_guild_read(members, now));
                }
                Outcome::Linked(ask, uuid) => {
                    actions.extend(self.linked_by_profile(ask, uuid));
                }
                Outcome::Named(ask, uuid, named) => {
                    actions.extend(self.auto_link_named(ask.player, uuid, named, now));
                }
                Outcome::Answer(ask, Err(text)) if matches!(ask.purpose, Purpose::Link(_)) => {
                    match ask.requester {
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
                    actions.extend(self.rank_level_found(uuid, level, now));
                }
                Outcome::Answer(ask, answer) if matches!(ask.purpose, Purpose::AutoAccept) => {
                    actions.extend(self.join_level_found(&ask.player, answer, now));
                }
                Outcome::Answer(ask, profile) => {
                    let (Some(requester), Purpose::Lookup(lookup)) = (ask.requester, ask.purpose)
                    else {
                        continue;
                    };
                    let (text, embed) = match profile.and_then(|profile| lookup.answer(&profile)) {
                        Ok(answer) => answer,
                        Err(text) => {
                            let embed = commands::failure_embed(lookup.definition().title, &text);
                            (text, embed)
                        }
                    };
                    actions.extend(match requester {
                        Requester::Game(chat) => self.reply_in_game(chat, text, now),
                        Requester::Slash(interaction, chat) => {
                            self.answer_in_game(chat, text);
                            vec![Action::EditResponse {
                                token: interaction.token,
                                embed,
                            }]
                        }
                    })
                }
            }
        }
        actions
    }
}
