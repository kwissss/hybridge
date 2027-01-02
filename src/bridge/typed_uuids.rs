// A UUID in place of a player's name, which staff type or a button holds.
use std::num::NonZeroU64;
use std::time::Instant;

use super::commands::moderation::PassedCommand;
use super::commands::{Definition, Kind};
use super::directory::{Missing, Player};
use super::fetches::unavailable;
use super::profile_links::ProfileLink;
use super::shown_name::ShownName;
use super::{Action, Core, Fetch, PlayerUuid, Requester};

pub(super) enum UuidCommand {
    Guild(PassedCommand),
    Ban(PassedCommand),
    Unban {
        officer: NonZeroU64,
        requester: Requester,
    },
    // A press on "Try again", by any member.
    Link(ProfileLink),
}

impl UuidCommand {
    fn waits(self) -> (Option<Action>, Self) {
        let passed_waits = |mut command: PassedCommand| {
            let (wait, reply) = command.reply.waits();
            command.reply = reply;
            (wait, command)
        };
        match self {
            UuidCommand::Guild(command) => {
                let (wait, command) = passed_waits(command);
                (wait, UuidCommand::Guild(command))
            }
            UuidCommand::Ban(command) => {
                let (wait, command) = passed_waits(command);
                (wait, UuidCommand::Ban(command))
            }
            UuidCommand::Unban { officer, requester } => {
                let (wait, requester) = requester.waits(true);
                (wait, UuidCommand::Unban { officer, requester })
            }
            // The gate of the link made it wait already.
            UuidCommand::Link(link) => (None, UuidCommand::Link(link)),
        }
    }
}

pub(super) fn typed_uuid(definition: &Definition, arguments: &[String]) -> Option<PlayerUuid> {
    let argument = definition.arguments.first()?;
    let names_player = matches!(argument.kind, Kind::Player | Kind::GuildMember);
    (arguments.first().filter(|_| names_player)).and_then(|typed| PlayerUuid::typed(typed))
}

impl Core {
    // The name that Mojang gave last, however old it is.
    pub(super) fn player_with(&self, uuid: PlayerUuid) -> Option<Player> {
        self.name_of(uuid).map(|name| Player {
            uuid,
            name: ShownName::new(name),
        })
    }

    pub(super) fn wait_for_name(
        &mut self,
        uuid: PlayerUuid,
        command: UuidCommand,
        now: Instant,
    ) -> Vec<Action> {
        let (wait, command) = command.waits();
        self.moderation.naming.push((uuid, command));
        let fetch = self.fetch(Fetch::NameOfUuid(uuid), now);
        wait.into_iter().chain(fetch).collect()
    }

    pub(super) fn mojang_named_uuid(
        &mut self,
        uuid: PlayerUuid,
        missing: Option<Missing>,
        now: Instant,
    ) -> Vec<Action> {
        let found = match missing {
            Some(Missing::NoPlayer) => Err("No player has this UUID.".to_string()),
            _ => (self.player_with(uuid)).ok_or_else(|| match missing {
                Some(limited @ Missing::Limited(_)) => limited.text(uuid.as_str()),
                _ => unavailable(&Fetch::NameOfUuid(uuid)),
            }),
        };
        let waited = |(asked, _): &mut (PlayerUuid, UuidCommand)| *asked == uuid;
        let commands: Vec<_> = self.moderation.naming.extract_if(.., waited).collect();
        (commands.into_iter())
            .flat_map(|(_, command)| match (command, found.clone()) {
                (UuidCommand::Guild(command), Ok(player)) => {
                    self.run_with_name(command, player, now)
                }
                (UuidCommand::Ban(command), Ok(player)) => self.ban_with_name(command, player, now),
                (UuidCommand::Guild(command) | UuidCommand::Ban(command), Err(text)) => {
                    self.refuse_moderation(command, Some(uuid), &text)
                }
                (UuidCommand::Unban { officer, requester }, found) => {
                    self.unban_found(officer, requester, found.map_err(Into::into))
                }
                (UuidCommand::Link(link), Ok(player)) => {
                    self.profile_link_found(link, Ok(player), now)
                }
                (UuidCommand::Link(link), Err(text)) => self.profile_link_unread(link, &text, now),
            })
            .collect()
    }
}
