use std::time::Instant;

use super::commands::level::{LEVEL, SkyBlockLevel, level_embed, level_line};
use super::commands::skyblock::{
    Answer, CATACOMBS, SKILLS, SLAYER, Skill, Slayer, catacombs_answer, skills_answer,
    slayer_answer,
};
use super::commands::{self, Definition};
use super::embeds::{RED, alert};
use super::lookups::{MemberProfile, Outcome, Purpose, UuidUse, Waiter};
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
            Lookup::Level => {
                let level = SkyBlockLevel::of(profile);
                Ok((level_line(&level), level_embed(&level)))
            }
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
                    self.settings.command_prefix,
                    lookup.definition().name
                );
                return self.lookup_failure(lookup.definition(), requester, text, now);
            }
        };
        if !self.settings.lookups {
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
        let outcomes = self
            .lookups
            .start(player, Some(requester), Purpose::Lookup(lookup), now);
        actions.extend(self.lookup_outcomes(outcomes, now));
        actions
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
                    let level = answer.map(|profile| SkyBlockLevel::of(&profile).level());
                    actions.extend(self.join_request(&player, check, Some(level), now));
                }
                Outcome::Answer(waiter, answer)
                    if matches!(waiter.purpose, Purpose::AutoAccept) =>
                {
                    actions.extend(self.join_level_found(&waiter.player, answer, now));
                }
                Outcome::Answer(waiter, profile) => {
                    let (Some(requester), Purpose::Lookup(lookup)) =
                        (waiter.requester, waiter.purpose)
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
