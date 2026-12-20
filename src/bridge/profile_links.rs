use std::num::NonZeroU64;
use std::time::Instant;

use super::accounts::{Link, LinkFinding};
use super::cards::GREEN;
use super::commands;
use super::directory::{Player, Unknown};
use super::discord_text::OutsideText;
use super::lookups::Question;
use super::{Action, Card, Core, Interaction, PlayerUuid, Response};

// A link through the Hypixel profile, whose reply was deferred.
pub(super) struct ProfileLink {
    member: NonZeroU64,
    // The profile must name this Discord username.
    username: String,
    interaction: Interaction,
}

impl Core {
    // Linking through the Hypixel profile reads the Discord name that the player set there.
    pub(super) fn start_profile_link(
        &mut self,
        member: NonZeroU64,
        username: &str,
        player: String,
        interaction: Interaction,
        now: Instant,
    ) -> Vec<Action> {
        if !self.settings.lookups() {
            let text = "Linking by Hypixel profile needs a Hypixel API key. Run /link without a name to get a code instead.";
            return vec![Action::Respond {
                interaction,
                response: Response::PrivateCard(commands::failure_card(
                    commands::link::LINK.title,
                    text,
                )),
            }];
        }
        let mut actions = vec![Action::Respond {
            interaction: interaction.clone(),
            response: Response::Deferred { ephemeral: true },
        }];
        let link = ProfileLink {
            member,
            username: username.to_string(),
            interaction,
        };
        self.links.finding.push(&player, LinkFinding::Profile(link));
        actions.extend(self.find_uuid(&player, now));
        actions
    }

    pub(super) fn profile_link_found(
        &mut self,
        link: ProfileLink,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        match found {
            Ok(Player { uuid, name }) => {
                self.links
                    .asking
                    .push(uuid, (link, name.plain().to_string()));
                self.ask_hypixel(Question::DiscordName(uuid), now)
            }
            Err(unknown) => vec![profile_link_failed(
                link.interaction,
                &unknown.text().to_string(),
            )],
        }
    }

    // The UUID is the one that the Hypixel profile was fetched by.
    pub(super) fn profile_link_answered(
        &mut self,
        uuid: PlayerUuid,
        named: &Result<Option<String>, String>,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for (
            ProfileLink {
                member,
                username,
                interaction,
            },
            player,
        ) in self.links.asking.collect(uuid)
        {
            let shown = OutsideText::from(&player);
            let text = match named {
                Ok(Some(named)) if named.eq_ignore_ascii_case(&username) => {
                    actions.extend(self.linked_by_profile(member, uuid, interaction, &player));
                    continue;
                }
                Ok(Some(_)) => format!("{shown}'s Hypixel profile names another Discord account."),
                Ok(None) => format!(
                    "{shown}'s Hypixel profile names no Discord account. Set it in the game in the profile menu under Social Media, then try again."
                ),
                Err(text) => text.clone(),
            };
            actions.push(profile_link_failed(interaction, &text));
        }
        actions
    }

    fn linked_by_profile(
        &mut self,
        member: NonZeroU64,
        uuid: PlayerUuid,
        interaction: Interaction,
        player: &str,
    ) -> Vec<Action> {
        let link = Link {
            discord: member,
            uuid,
        };
        let replaced = self.links.set(link.clone());
        let mut actions = vec![
            Action::EditResponse {
                interaction,
                card: Card::titled(
                    commands::link::LINK.title,
                    &format!("You are linked to {}.", OutsideText::from(player)),
                    GREEN,
                ),
            },
            self.save_links(),
        ];
        actions.extend(self.relinked(&replaced, &link));
        actions
    }
}

fn profile_link_failed(interaction: Interaction, text: &str) -> Action {
    Action::EditResponse {
        interaction,
        card: commands::failure_card(commands::link::LINK.title, text),
    }
}
