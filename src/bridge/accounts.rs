use std::collections::{HashMap, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::chat_line::Chat;
use super::commands::{self, Level, result_embed};
use super::embeds::{Embed, GREEN, YELLOW};
use super::lookups::{LinkCheck, Waiter};
use super::{Action, Button, Core, Interaction, Outgoing, Requester, Response, in_game};

// A link code works once, and only for this long.
const CODE_LIFETIME: Duration = Duration::from_secs(600);
// Letters and digits that no one mixes up, such as 0 and O.
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

// A Discord member paired with a Minecraft account.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub discord: NonZeroU64,
    pub minecraft: String,
}

// Where the answer to a link code goes.
pub enum LinkAnswer {
    Chat(Chat),
    Private,
}

#[derive(Default)]
pub struct Links {
    links: Vec<Link>,
    // A code waits for !link in guild chat, with the member and their /link reply.
    codes: HashMap<String, (NonZeroU64, String, Instant)>,
}

impl Links {
    pub fn new(links: Vec<Link>) -> Self {
        Self {
            links,
            codes: HashMap::new(),
        }
    }

    pub fn all(&self) -> &[Link] {
        &self.links
    }

    pub fn of_discord(&self, discord: NonZeroU64) -> Option<&Link> {
        self.links.iter().find(|link| link.discord == discord)
    }

    pub fn of_player(&self, player: &str) -> Option<&Link> {
        self.links
            .iter()
            .find(|link| link.minecraft.eq_ignore_ascii_case(player))
    }

    // One Discord member has one Minecraft account, and the other way round.
    fn set(&mut self, link: Link) {
        self.links.retain(|other| {
            other.discord != link.discord && !other.minecraft.eq_ignore_ascii_case(&link.minecraft)
        });
        self.links.push(link);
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
        let private = self.private_way(&code);
        let text = match self.links.of_discord(member) {
            Some(link) => format!(
                "You are linked to {}. Type `{prefix}link {code}` in guild chat{private} within 10 minutes to link another account instead.",
                link.minecraft
            ),
            None => format!(
                "Type `{prefix}link {code}` in guild chat{private} within 10 minutes to link your Minecraft account."
            ),
        };
        vec![Action::Respond {
            interaction,
            response: Response::Embed {
                embed: result_embed(commands::LINK.title, &text, YELLOW),
                ephemeral: true,
            },
        }]
    }

    // The sender of the guild chat line owns the Minecraft account, so the code links it.
    pub(super) fn redeem_link_code(
        &mut self,
        player: &str,
        code: &str,
        answer: LinkAnswer,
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
            return self.link_reply(answer, player, text, now);
        };
        let link = Link {
            discord: member,
            minecraft: player.to_string(),
        };
        self.links.set(link.clone());
        let mut actions = self.link_reply(
            answer,
            player,
            format!("{player} is now linked to Discord."),
            now,
        );
        actions.extend(self.sync_link(&link));
        actions.push(Action::EditResponse {
            token,
            embed: result_embed(
                commands::LINK.title,
                &format!("You are linked to {player}."),
                GREEN,
            ),
        });
        actions.push(self.save_links());
        actions
    }

    // A private link attempt gets a private answer, so nothing of it reaches guild chat.
    fn link_reply(
        &mut self,
        answer: LinkAnswer,
        player: &str,
        text: String,
        now: Instant,
    ) -> Vec<Action> {
        match answer {
            LinkAnswer::Chat(chat) => self.reply_in_game(chat, text, now),
            LinkAnswer::Private => {
                self.send_queue.push_back(Outgoing {
                    text: format!("msg {player} {}", in_game::hypixel_safe(&text)),
                    origin: None,
                    last_part: true,
                });
                vec![]
            }
        }
    }

    // Players outside the guild link with a private message to the bridge account.
    fn private_way(&self, code: &str) -> String {
        match &self.bridge_account {
            Some(account) => format!(
                ", or privately with `/msg {account} {}link {code}`",
                self.settings.command_prefix
            ),
            None => String::new(),
        }
    }

    // The buttons act for whoever presses them, so each member changes only their own link.
    pub(super) fn link_hint(&self, member: NonZeroU64) -> (Embed, Vec<Button>) {
        if let Some(link) = self.links.of_discord(member) {
            let text = format!(
                "You are linked to {}. Run /link to link another account, or /unlink to remove the link.",
                link.minecraft
            );
            let buttons = vec![
                Button {
                    id: "link-code".into(),
                    label: "Link another account",
                    danger: false,
                },
                Button {
                    id: "unlink".into(),
                    label: "Unlink",
                    danger: true,
                },
            ];
            return (result_embed(commands::LINK.title, &text, GREEN), buttons);
        }
        let text = format!(
            "To link, run /link here on Discord. It gives a code that you type as `{}link <code>` in guild chat in the game, or in a private message to the bridge account.",
            self.settings.command_prefix
        );
        let button = Button {
            id: "link-code".into(),
            label: "Get a link code",
            danger: false,
        };
        (
            result_embed(commands::LINK.title, &text, YELLOW),
            vec![button],
        )
    }

    // An operator can remove anyone's link; a member only their own.
    pub(super) fn unlink(
        &mut self,
        member: NonZeroU64,
        level: Level,
        player: Option<String>,
        interaction: Interaction,
    ) -> Vec<Action> {
        let respond = |text: &str, color| Action::Respond {
            interaction: interaction.clone(),
            response: Response::Embed {
                embed: result_embed(commands::UNLINK.title, text, color),
                ephemeral: true,
            },
        };
        let link = match player {
            Some(_) if level < Level::Operator => {
                return vec![respond(
                    "Only operators can unlink another member.",
                    super::embeds::RED,
                )];
            }
            Some(player) => self.links.of_player(&player).cloned(),
            None => self.links.of_discord(member).cloned(),
        };
        let Some(link) = link else {
            return vec![respond("There is no such link.", super::embeds::RED)];
        };
        self.links.links.retain(|other| *other != link);
        let mut actions = vec![
            respond(
                &format!("The link to {} is removed.", link.minecraft),
                GREEN,
            ),
            self.save_links(),
        ];
        actions.extend(self.unsync(link.discord));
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
                    embed: commands::failure_embed(commands::LINK.title, text),
                    ephemeral: true,
                },
            }];
        }
        let mut actions = vec![Action::Respond {
            interaction: interaction.clone(),
            response: Response::Deferred { ephemeral: true },
        }];
        let check = LinkCheck {
            member,
            username: username.to_string(),
        };
        let outcomes = self.lookups.start(
            player,
            Requester::Slash(interaction, None),
            Some(check),
            now,
        );
        actions.extend(self.lookup_outcomes(outcomes, now));
        actions
    }

    pub(super) fn linked_by_profile(&mut self, waiter: Waiter) -> Vec<Action> {
        let (Some(check), Requester::Slash(interaction, _)) = (waiter.link, waiter.requester)
        else {
            return vec![];
        };
        let link = Link {
            discord: check.member,
            minecraft: waiter.player.clone(),
        };
        self.links.set(link.clone());
        let mut actions = vec![
            Action::EditResponse {
                token: interaction.token,
                embed: result_embed(
                    commands::LINK.title,
                    &format!("You are linked to {}.", waiter.player),
                    GREEN,
                ),
            },
            self.save_links(),
        ];
        actions.extend(self.sync_link(&link));
        actions
    }

    pub(super) fn save_links(&self) -> Action {
        Action::SaveLinks(self.links.links.clone())
    }
}
