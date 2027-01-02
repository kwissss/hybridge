// A mention of a Discord member in place of a player's name, which means the Minecraft account of
// their link.
use std::num::NonZeroU64;
use std::time::Instant;

use super::commands::boop::Greeting;
use super::commands::moderation::PassedCommand;
use super::commands::run::without_signs;
use super::commands::{Definition, Invocation, Kind, failure_card};
use super::directory::{Missing, Player, valid_player_name};
use super::lookup_answers::failure;
use super::repeated_text::RepeatedText;
use super::shown_name::ShownName;
use super::{Action, Caller, CommandAnswer, Core, Fetch, MentionNames, PlayerUuid, Requester};

// "<@123>" or "<@!123>", which signs can follow as they can a name.
pub(super) fn mention(text: &str) -> Option<NonZeroU64> {
    let (id, signs) = text.trim().strip_prefix("<@")?.split_once('>')?;
    let member = id.strip_prefix('!').unwrap_or(id).parse().ok()?;
    without_signs(signs).is_empty().then_some(member)
}

pub(super) fn mentioned_in(definition: &Definition, arguments: &[String]) -> Option<NonZeroU64> {
    let mut with_text = definition.arguments.iter().zip(arguments);
    let (_, player) = with_text.find(|(argument, _)| argument.kind == Kind::Player)?;
    mention(player)
}

// Discord text for the mention itself, or plain text for a name.
pub(super) fn unlinked(who: &str) -> String {
    format!("{who} has no linked Minecraft account. Type their Minecraft name instead.")
}

// For an answer in the bridge channel and in the game, where a mention shows no name.
pub(super) fn unlinked_by_name(
    member: NonZeroU64,
    names: &MentionNames,
    filtered_words: &[String],
) -> String {
    let name = (names.users.get(&member.get()))
        .map(|name| RepeatedText::new(name, &MentionNames::default(), filtered_words).words)
        .unwrap_or_default();
    // Pridge takes a colon and a space for the name before a Discord message.
    match name.trim_end_matches([':', ' ']) {
        "" => unlinked("This Discord member"),
        name => unlinked(name),
    }
}

impl Core {
    // For a command that answers everybody. A private one makes its requester private first, or reads
    // the mention itself after its check of the level.
    pub(super) fn with_mentioned(
        &mut self,
        mut invocation: Invocation,
    ) -> Result<Invocation, Vec<Action>> {
        // Only a message on Discord mentions members.
        let member = match invocation.caller {
            Caller::Game(_) => None,
            Caller::Discord(_) => mentioned_in(invocation.definition, &invocation.arguments),
        };
        let Some(member) = member else {
            return Ok(invocation);
        };
        let Some(link) = self.links.of_discord(member) else {
            let filtered_words = self.settings.filtered_words();
            let text = unlinked_by_name(member, &invocation.names, filtered_words);
            let answer = failure(invocation.definition, text).outside();
            return Err(self.answer(invocation.requester, answer));
        };
        invocation.mentioned = Some(self.player_of_link(link));
        Ok(invocation)
    }

    // The private answer of a slash command shows the mention itself.
    pub(super) fn refuse_unlinked(
        &mut self,
        title: &str,
        member: NonZeroU64,
        requester: Requester,
    ) -> Vec<Action> {
        let card = failure_card(title, &unlinked(&format!("<@{member}>")));
        self.answer(requester, CommandAnswer::on_discord(card).private())
    }
}

// What the member or the officer hears when nobody can say that the kept name is right.
pub(super) const UNKNOWN_NAME: &str =
    "Hybridge doesn't know the current name of this player. Type their Minecraft name instead.";

// A command that sends the name of the linked player to Hypixel.
pub(super) enum NamedCommand {
    Greeting(&'static Greeting, Requester),
    Officer(Box<PassedCommand>),
}

impl NamedCommand {
    fn waits(self) -> (Option<Action>, Self) {
        match self {
            NamedCommand::Greeting(greeting, requester) => {
                let (wait, requester) = requester.waits(false);
                (wait, NamedCommand::Greeting(greeting, requester))
            }
            NamedCommand::Officer(mut command) => {
                let (wait, reply) = command.reply.waits();
                command.reply = reply;
                (wait, NamedCommand::Officer(command))
            }
        }
    }
}

// A command that waits until Mojang says who has the kept name now. It is no entry of a `Waiting`,
// because an announcement can come from the kept names, and then the check would compare the link
// with itself.
pub(super) struct NameCheck {
    uuid: PlayerUuid,
    // In lowercase.
    name: String,
    command: NamedCommand,
}

impl Core {
    // Whether a command waits for Mojang's answer about the name, which is in lowercase.
    pub(super) fn checks_name(&self, name: &str) -> bool {
        self.name_checks.iter().any(|check| check.name == name)
    }

    // The kept name of a link can be old, and another player can have it now.
    pub(super) fn with_current_name(
        &mut self,
        uuid: PlayerUuid,
        command: NamedCommand,
        now: Instant,
    ) -> Vec<Action> {
        let kept = self.name_of(uuid).filter(|name| valid_player_name(name));
        let Some(name) = kept.map(String::from) else {
            return self.name_checked(command, Err(UNKNOWN_NAME.into()), now);
        };
        if self.directory.has_fresh_name(uuid) {
            let name = ShownName::new(&name);
            return self.name_checked(command, Ok(Player { uuid, name }), now);
        }
        let (wait, command) = command.waits();
        let name = name.to_ascii_lowercase();
        self.name_checks.push(NameCheck {
            uuid,
            name: name.clone(),
            command,
        });
        let fetch = self.fetch(Fetch::UuidOfName(name), now);
        wait.into_iter().chain(fetch).collect()
    }

    // Mojang's own answer about a name, which is in lowercase.
    pub(super) fn mojang_named(
        &mut self,
        name: &str,
        found: &Result<(PlayerUuid, String), Missing>,
        now: Instant,
    ) -> Vec<Action> {
        let waited = |check: &mut NameCheck| check.name == name;
        let checks: Vec<NameCheck> = self.name_checks.extract_if(.., waited).collect();
        (checks.into_iter())
            .flat_map(|check| {
                let player = match found {
                    Ok((uuid, name)) if *uuid == check.uuid => Ok(Player {
                        uuid: *uuid,
                        name: ShownName::new(name),
                    }),
                    Err(limited @ Missing::Limited(_)) => Err(limited.text(name)),
                    _ => Err(UNKNOWN_NAME.into()),
                };
                self.name_checked(check.command, player, now)
            })
            .collect()
    }

    // Err with the text for a player whose current name nobody confirmed.
    fn name_checked(
        &mut self,
        command: NamedCommand,
        player: Result<Player, String>,
        now: Instant,
    ) -> Vec<Action> {
        match command {
            NamedCommand::Greeting(greeting, requester) => {
                self.greet_mentioned(greeting, requester, player, now)
            }
            NamedCommand::Officer(command) => self.mentioned_named(*command, player, now),
        }
    }
}
