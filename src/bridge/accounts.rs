use std::collections::{HashMap, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::chat_line::Chat;
use super::commands::{self, Level, result_embed};
use super::directory::{Player, Unknown, Waiting};
use super::embeds::{Embed, GREEN, YELLOW};
use super::lookups::{LinkCheck, Purpose, Waiter};
use super::{Action, Button, Core, Interaction, Part, Requester, Response};

// A link code works once, and only for this long.
const CODE_LIFETIME: Duration = Duration::from_secs(600);
// Letters and digits that no one mixes up, such as 0 and O.
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

// A Discord member paired with a Minecraft account.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub discord: NonZeroU64,
    pub uuid: String,
    // The name at the time of the link, shown only while the directory knows no name for the
    // UUID. It never identifies the player.
    pub minecraft: String,
}

#[derive(Default)]
pub struct Links {
    pub(super) links: Vec<Link>,
    // A code waits for !link in guild chat, with the member and their /link reply.
    codes: HashMap<String, (NonZeroU64, String, Instant)>,
    pub(super) finding: Waiting<LinkFinding>,
}

pub(super) enum LinkFinding {
    // The sender of a link code, whose /link reply waits for the link.
    Code {
        member: NonZeroU64,
        token: String,
        chat: Chat,
    },
    // A /forcelink, whose reply was deferred.
    Force {
        admin: NonZeroU64,
        member: NonZeroU64,
        token: String,
    },
    // An unlink by player name.
    Unlink(Requester),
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

// Discord's interaction token is a secret, so a code from it cannot be guessed.
fn code_from(token: &str) -> String {
    let mut hasher = DefaultHasher::new();
    token.hash(&mut hasher);
    let mut value = hasher.finish();
    (0..6)
        .map(|_| {
            let letter = CODE_ALPHABET[(value % CODE_ALPHABET.len() as u64) as usize];
            value /= CODE_ALPHABET.len() as u64;
            letter as char
        })
        .collect()
}

impl Core {
    // A player whom the player directory does not know has no link that the bridge can find.
    pub(super) fn link_of_player(&self, player: &str) -> Option<&Link> {
        self.link_of_uuid(self.uuid_of(player)?)
    }

    pub(super) fn link_of_uuid(&self, uuid: &str) -> Option<&Link> {
        self.links.links.iter().find(|link| link.uuid == uuid)
    }

    pub(super) fn link_name<'a>(&'a self, link: &'a Link) -> &'a str {
        self.name_of(&link.uuid).unwrap_or(&link.minecraft)
    }

    pub(super) fn start_link(
        &mut self,
        member: NonZeroU64,
        interaction: Interaction,
        now: Instant,
    ) -> Vec<Action> {
        self.links.codes.retain(|_, (_, _, expires)| now < *expires);
        let code = code_from(&interaction.token);
        self.links.codes.insert(
            code.clone(),
            (member, interaction.token.clone(), now + CODE_LIFETIME),
        );
        let prefix = &self.settings.command_prefix;
        // A code from a linked member switches their link to another account.
        let text = match self.links.of_discord(member) {
            Some(link) => format!(
                "You are linked to {}. Type `{prefix}link {code}` in guild chat within 10 minutes to link another account instead.",
                self.link_name(link)
            ),
            None => format!(
                "Type `{prefix}link {code}` in guild chat within 10 minutes to link your Minecraft account.{}",
                self.outside_guild_way()
            ),
        };
        vec![Action::Respond {
            interaction,
            response: Response::Embed {
                embed: result_embed(commands::link::LINK.title, &text, YELLOW),
                ephemeral: true,
            },
        }]
    }

    // The sender of the guild chat line owns the Minecraft account, so the code links it.
    pub(super) fn redeem_link_code(
        &mut self,
        player: &str,
        code: &str,
        chat: Chat,
        now: Instant,
    ) -> Vec<Action> {
        let waiting = self
            .links
            .codes
            .remove(&code.to_ascii_uppercase())
            .filter(|(_, _, expires)| now < *expires);
        let Some((member, token, _)) = waiting else {
            let text = if code.is_empty() {
                format!(
                    "Run /link on Discord to get a code, then type {}link <code> here.",
                    self.settings.command_prefix
                )
            } else {
                "That link code is wrong or expired.".into()
            };
            return self.reply_in_game(chat, text, now);
        };
        let finding = LinkFinding::Code {
            member,
            token,
            chat,
        };
        self.links.finding.push(player, finding);
        self.find_uuid(player, now)
    }

    // The player is the name as the player directory knows it.
    pub(super) fn link_code_found(
        &mut self,
        member: NonZeroU64,
        token: String,
        chat: Chat,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        let Player { uuid, name: player } = match found {
            Ok(player) => player,
            Err(unknown) => {
                let text = unknown.text();
                let mut actions = self.reply_in_game(chat, text.clone(), now);
                actions.push(Action::EditResponse {
                    token,
                    embed: commands::failure_embed(commands::link::LINK.title, &text),
                });
                return actions;
            }
        };
        let link = Link {
            discord: member,
            uuid,
            minecraft: player.clone(),
        };
        let replaced = self.links.set(link.clone());
        let mut actions =
            self.reply_in_game(chat, format!("{player} is now linked to Discord."), now);
        actions.extend(self.sync_link(&link));
        actions.extend(replaced.iter().filter_map(|old| self.unsync(old.discord)));
        actions.push(Action::EditResponse {
            token,
            embed: result_embed(
                commands::link::LINK.title,
                &format!("You are linked to {player}."),
                GREEN,
            ),
        });
        actions.push(self.save_links());
        actions
    }

    // The buttons act for whoever presses them, so each member changes only their own link.
    pub(super) fn link_hint(&self, member: NonZeroU64) -> (Embed, Vec<Button>) {
        if let Some(link) = self.links.of_discord(member) {
            let text = format!(
                "You are linked to {}. Run /link to link another account, or /unlink to remove the link.",
                self.link_name(link)
            );
            let buttons = vec![
                Button {
                    id: LINK_CODE_BUTTON.into(),
                    label: "Link another account",
                    danger: false,
                },
                Button {
                    id: UNLINK_BUTTON.into(),
                    label: "Unlink",
                    danger: true,
                },
            ];
            return (
                result_embed(commands::link::LINK.title, &text, GREEN),
                buttons,
            );
        }
        let text = format!(
            "To link, run /link here on Discord. It gives a code that you type as `{}link <code>` in guild chat in the game.{}",
            self.settings.command_prefix,
            self.outside_guild_way()
        );
        let button = Button {
            id: LINK_CODE_BUTTON.into(),
            label: "Get a link code",
            danger: false,
        };
        (
            result_embed(commands::link::LINK.title, &text, YELLOW),
            vec![button],
        )
    }

    // A player outside the guild cannot use guild chat, but the Hypixel profile needs the key.
    fn outside_guild_way(&self) -> &'static str {
        if self.settings.lookups {
            " Not in the guild? Run /link with your Minecraft name instead. It checks the Discord name on your Hypixel profile."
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
                response: Response::Embed {
                    embed: commands::failure_embed(title, "That is not a valid player name."),
                    ephemeral: true,
                },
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
                    embed: commands::failure_embed(title, &unknown.text()),
                }];
            }
        };
        let before = self.links.of_discord(member).cloned();
        let link = Link {
            discord: member,
            uuid,
            minecraft: player.clone(),
        };
        let replaced = self.links.set(link.clone());
        let mut text = format!("<@{member}> is linked to {player}.");
        if let Some(before) = before.filter(|before| before.uuid != link.uuid) {
            text.push_str(&format!(
                " It replaces their link to {}.",
                self.link_name(&before)
            ));
        }
        for old in &replaced {
            text.push_str(&format!(
                " It replaces the link of <@{}> to {}.",
                old.discord,
                self.link_name(old)
            ));
        }
        let mut actions = vec![
            Action::EditResponse {
                token,
                embed: result_embed(title, &text, GREEN),
            },
            self.save_links(),
            Action::audit(commands::audit_embed(
                title,
                admin,
                &format!("/forcelink <@{member}> {player}"),
                &text,
                GREEN,
            )),
        ];
        actions.extend(self.sync_link(&link));
        actions.extend(replaced.iter().filter_map(|old| self.unsync(old.discord)));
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
            response: Response::Embed {
                embed: result_embed(commands::link::UNLINK.title, text, color),
                ephemeral: true,
            },
        };
        let link = match player {
            Some(_) if level < Level::Admin => {
                return vec![respond(
                    "Only admins can unlink another member.",
                    super::embeds::RED,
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
            return vec![respond("There is no such link.", super::embeds::RED)];
        };
        let mut actions = vec![respond(
            &format!("The link to {} is removed.", self.link_name(&link)),
            GREEN,
        )];
        actions.extend(self.remove_link(&link));
        actions
    }

    // Linking through the Hypixel profile reads the Discord name that the player set there.
    pub(super) fn start_profile_link(
        &mut self,
        member: NonZeroU64,
        username: &str,
        player: String,
        interaction: Interaction,
        now: Instant,
    ) -> Vec<Action> {
        if !self.settings.lookups {
            let text = "Linking through the Hypixel profile needs the Hypixel API key. Run /link without a player to get a code instead.";
            return vec![Action::Respond {
                interaction,
                response: Response::Embed {
                    embed: commands::failure_embed(commands::link::LINK.title, text),
                    ephemeral: true,
                },
            }];
        }
        let mut actions = vec![Action::Respond {
            interaction: interaction.clone(),
            response: Response::Deferred { ephemeral: true },
        }];
        let check = LinkCheck::Member {
            member,
            username: username.to_string(),
        };
        actions.extend(self.look_up(
            player,
            Some(Requester::Slash(interaction, None)),
            Purpose::Link(check),
            now,
        ));
        actions
    }

    // The UUID is the one that the Hypixel profile was fetched by.
    pub(super) fn linked_by_profile(&mut self, waiter: Waiter, uuid: String) -> Vec<Action> {
        let (
            Purpose::Link(LinkCheck::Member { member, .. }),
            Some(Requester::Slash(interaction, _)),
        ) = (waiter.purpose, waiter.requester)
        else {
            return vec![];
        };
        let link = Link {
            discord: member,
            uuid,
            minecraft: waiter.player.clone(),
        };
        let replaced = self.links.set(link.clone());
        let mut actions = vec![
            Action::EditResponse {
                token: interaction.token,
                embed: result_embed(
                    commands::link::LINK.title,
                    &format!("You are linked to {}.", waiter.player),
                    GREEN,
                ),
            },
            self.save_links(),
        ];
        actions.extend(self.sync_link(&link));
        actions.extend(replaced.iter().filter_map(|old| self.unsync(old.discord)));
        actions
    }

    pub(super) fn remove_link(&mut self, link: &Link) -> Vec<Action> {
        self.links.links.retain(|other| other != link);
        let mut actions = vec![self.save_links(), self.refuse_auto_link(link)];
        actions.extend(self.unsync(link.discord));
        actions
    }

    // The sender of the guild chat line owns the Minecraft account, so they can remove its link.
    pub(super) fn unlink_in_game(&mut self, player: &str, chat: Chat, now: Instant) -> Vec<Action> {
        let finding = LinkFinding::Unlink(Requester::Game(chat));
        self.links.finding.push(player, finding);
        self.find_uuid(player, now)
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
            .and_then(|player| self.link_of_uuid(&player.uuid))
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
                vec![Action::EditResponse {
                    token: interaction.token,
                    embed: result_embed(commands::link::UNLINK.title, &text, super::embeds::RED),
                }]
            }
            (Requester::Slash(interaction, _), Some(link)) => {
                let text = format!("The link to {} is removed.", self.link_name(&link));
                let mut actions = vec![Action::EditResponse {
                    token: interaction.token,
                    embed: result_embed(commands::link::UNLINK.title, &text, GREEN),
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
