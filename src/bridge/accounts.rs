use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Instant;

use super::cards::{GREEN, YELLOW, escaped};
use super::commands::{self, Level};
use super::directory::{Player, Unknown, Waiting};
use super::link_codes::LinkCode;
use super::lookups::Asking;
use super::profile_links::ProfileLink;
use super::{Action, Button, Card, Core, Interaction, Part, PlayerUuid, Requester, Response};

// A Discord member paired with a Minecraft account.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub discord: NonZeroU64,
    pub uuid: PlayerUuid,
}

#[derive(Default)]
pub struct Links {
    pub(super) links: Vec<Link>,
    // A code waits for !link in guild chat.
    pub(super) codes: HashMap<String, LinkCode>,
    pub(super) finding: Waiting<LinkFinding>,
    // With the name as Mojang writes it.
    pub(super) asking: Asking<(ProfileLink, String)>,
}

pub(super) enum LinkFinding {
    // A /forcelink, whose reply was deferred.
    Force {
        admin: NonZeroU64,
        member: NonZeroU64,
        token: String,
    },
    // An unlink by player name.
    Unlink(Requester),
    Profile(ProfileLink),
}

// The buttons under the link hint, which anyone in the channel can press.
pub(super) const LINK_CODE_BUTTON: &str = "link-code";
pub(super) const UNLINK_BUTTON: &str = "unlink";

impl Links {
    pub fn new(links: Vec<Link>) -> Self {
        Self {
            links,
            codes: HashMap::new(),
            finding: Waiting::default(),
            asking: Asking::default(),
        }
    }

    pub fn all(&self) -> &[Link] {
        &self.links
    }

    pub fn of_discord(&self, discord: NonZeroU64) -> Option<&Link> {
        self.links.iter().find(|link| link.discord == discord)
    }

    // One Discord member has one Minecraft account, and the other way round.
    // The links it replaces, whose members lose what only a link gives.
    pub(super) fn set(&mut self, link: Link) -> Vec<Link> {
        let (kept, replaced) = std::mem::take(&mut self.links)
            .into_iter()
            .partition(|other| other.discord != link.discord && other.uuid != link.uuid);
        self.links = kept;
        self.links.push(link.clone());
        replaced
            .into_iter()
            .filter(|old: &Link| old.discord != link.discord)
            .collect()
    }
}

impl Core {
    // A player whom the player directory does not know has no link that the bridge can find.
    pub(super) fn link_of_player(&self, player: &str) -> Option<&Link> {
        self.link_of_uuid(self.uuid_of(player)?)
    }

    pub(super) fn link_of_uuid(&self, uuid: PlayerUuid) -> Option<&Link> {
        self.links.links.iter().find(|link| link.uuid == uuid)
    }

    pub(super) fn link_name<'a>(&'a self, link: &'a Link) -> &'a str {
        self.shown_name(&link.uuid)
    }

    // The buttons act for whoever presses them, so each member changes only their own link.
    pub(super) fn link_hint(&self, member: NonZeroU64) -> Card {
        if let Some(link) = self.links.of_discord(member) {
            let text = format!(
                "You are linked to {}. Run /link to link another account, or /unlink to remove the link.",
                escaped(self.link_name(link))
            );
            let buttons = vec![
                Button {
                    id: LINK_CODE_BUTTON.into(),
                    label: "Link another account",
                    danger: false,
                    emoji: None,
                    disabled: false,
                },
                Button {
                    id: UNLINK_BUTTON.into(),
                    label: "Unlink",
                    danger: true,
                    emoji: None,
                    disabled: false,
                },
            ];
            return Card {
                buttons,
                ..Card::titled(commands::link::LINK.title, &text, GREEN)
            };
        }
        let text = format!(
            "To link, run /link here, then type `{}link <code>` in guild chat.{}",
            self.settings.command_prefix(),
            self.outside_guild_way()
        );
        let button = Button {
            id: LINK_CODE_BUTTON.into(),
            label: "Get a link code",
            danger: false,
            emoji: None,
            disabled: false,
        };
        Card {
            buttons: vec![button],
            ..Card::titled(commands::link::LINK.title, &text, YELLOW)
        }
    }

    // A player outside the guild cannot use guild chat, but the Hypixel profile needs the key.
    pub(super) fn outside_guild_way(&self) -> &'static str {
        if self.settings.lookups() {
            " Not in the guild? Run /link with your Minecraft name. It checks your Hypixel profile for your Discord name."
        } else {
            ""
        }
    }

    // An admin vouches for the pair, so the link replaces whatever links either side had.
    pub(super) fn force_link(
        &mut self,
        admin: NonZeroU64,
        member: NonZeroU64,
        player: String,
        interaction: Interaction,
        now: Instant,
    ) -> Vec<Action> {
        let title = commands::link::FORCELINK.title;
        if !commands::valid_player_name(&player) {
            return vec![Action::Respond {
                interaction,
                response: Response::PrivateCard(commands::failure_card(
                    title,
                    "That is not a valid player name.",
                )),
            }];
        }
        let mut actions = vec![Action::Respond {
            interaction: interaction.clone(),
            response: Response::Deferred { ephemeral: true },
        }];
        let finding = LinkFinding::Force {
            admin,
            member,
            token: interaction.token,
        };
        self.links.finding.push(&player, finding);
        actions.extend(self.find_uuid(&player, now));
        actions
    }

    // The player is the name as the player directory knows it.
    pub(super) fn force_link_found(
        &mut self,
        admin: NonZeroU64,
        member: NonZeroU64,
        token: String,
        found: Result<Player, Unknown>,
    ) -> Vec<Action> {
        let title = commands::link::FORCELINK.title;
        let Player { uuid, name: player } = match found {
            Ok(player) => player,
            Err(unknown) => {
                return vec![Action::EditResponse {
                    token,
                    card: commands::failure_card(title, &escaped(&unknown.text())),
                }];
            }
        };
        let before = self.links.of_discord(member).cloned();
        let link = Link {
            discord: member,
            uuid,
        };
        let replaced = self.links.set(link.clone());
        let mut text = format!("<@{member}> is linked to {}.", escaped(&player));
        if let Some(before) = before.filter(|before| before.uuid != link.uuid) {
            text.push_str(&format!(
                " It replaces their link to {}.",
                escaped(self.link_name(&before))
            ));
        }
        for old in &replaced {
            text.push_str(&format!(
                " It replaces the link of <@{}> to {}.",
                old.discord,
                escaped(self.link_name(old))
            ));
        }
        let mut actions = vec![
            Action::EditResponse {
                token,
                card: Card::titled(title, &text, GREEN),
            },
            self.save_links(),
            Action::audit(commands::audit_entry(
                title,
                admin,
                &format!("/forcelink <@{member}> {player}"),
                &text,
                GREEN,
            )),
        ];
        actions.extend(self.relinked(&replaced, &link));
        actions
    }

    // An admin can remove anyone's link; a member only their own.
    pub(super) fn unlink(
        &mut self,
        member: NonZeroU64,
        level: Level,
        player: Option<String>,
        interaction: Interaction,
        now: Instant,
    ) -> Vec<Action> {
        let respond = |text: &str, color| Action::Respond {
            interaction: interaction.clone(),
            response: Response::PrivateCard(Card::titled(
                commands::link::UNLINK.title,
                text,
                color,
            )),
        };
        let link = match player {
            Some(_) if level < Level::Admin => {
                return vec![respond(
                    "Only admins can unlink another member.",
                    super::cards::RED,
                )];
            }
            Some(player) => {
                let mut actions = vec![Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::Deferred { ephemeral: true },
                }];
                let finding = LinkFinding::Unlink(Requester::Slash(interaction, None));
                self.links.finding.push(&player, finding);
                actions.extend(self.find_uuid(&player, now));
                return actions;
            }
            None => self.links.of_discord(member).cloned(),
        };
        let Some(link) = link else {
            return vec![respond("There is no such link.", super::cards::RED)];
        };
        let mut actions = vec![respond(
            &format!("The link to {} is removed.", escaped(self.link_name(&link))),
            GREEN,
        )];
        actions.extend(self.remove_link(&link));
        actions
    }

    pub(super) fn relinked(&mut self, replaced: &[Link], link: &Link) -> Vec<Action> {
        let mut actions: Vec<Action> = replaced.iter().flat_map(|old| self.unsync(old)).collect();
        actions.extend(self.sync_link(link));
        actions
    }

    pub(super) fn remove_link(&mut self, link: &Link) -> Vec<Action> {
        self.links.links.retain(|other| other != link);
        let mut actions = vec![self.save_links(), self.refuse_auto_link(link)];
        actions.extend(self.unsync(link));
        actions
    }

    // The player is the name as the player directory knows it. A slash reply was deferred.
    pub(super) fn unlink_found(
        &mut self,
        requester: Requester,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        let link = found
            .as_ref()
            .ok()
            .and_then(|player| self.link_of_uuid(player.uuid))
            .cloned();
        let player = match &found {
            Ok(player) => player.name.clone(),
            Err(unknown) => unknown.name.clone(),
        };
        match (requester, link) {
            (Requester::Game(chat), None) => {
                self.reply_in_game(chat, format!("{player} is not linked to Discord."), now)
            }
            (Requester::Game(chat), Some(link)) => {
                let mut actions = self.remove_link(&link);
                actions.extend(self.reply_in_game(
                    chat,
                    format!("{player} is no longer linked to Discord."),
                    now,
                ));
                actions
            }
            (Requester::Slash(interaction, _), None) => {
                let text = found
                    .err()
                    .map_or_else(|| "There is no such link.".into(), |unknown| unknown.text());
                let text = escaped(&text);
                vec![Action::EditResponse {
                    token: interaction.token,
                    card: Card::titled(commands::link::UNLINK.title, &text, super::cards::RED),
                }]
            }
            (Requester::Slash(interaction, _), Some(link)) => {
                let text = format!("The link to {} is removed.", escaped(self.link_name(&link)));
                let mut actions = vec![Action::EditResponse {
                    token: interaction.token,
                    card: Card::titled(commands::link::UNLINK.title, &text, GREEN),
                }];
                actions.extend(self.remove_link(&link));
                actions
            }
        }
    }

    pub(super) fn save_links(&self) -> Action {
        Action::Save(Part::Links(self.links.links.clone()))
    }
}
