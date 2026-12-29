use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use super::commands::player_commands::PlayerCommand;
use super::commands::{self, Definition, Invocation};
use super::directory::Player;
use super::discord_text::OutsideText;
use super::lookups::{Asking, Question, Read};
use super::player_api::{OtherMember, Profile};
use super::{Action, Caller, CommandAnswer, Core, PlayerUuid, Requester};

pub(super) const NO_API_KEY: &str = "Lookups need a Hypixel key. Ask an admin to set one.";

// An answer shows the time of its data from this age on.
const OLD_READ: Duration = Duration::from_secs(5 * 60);

// A player's data on their selected profile, for a lookup.
pub struct MemberProfile {
    // As Mojang writes the name.
    pub player: String,
    pub profile: String,
    // The member's object in Hypixel's profile, which each lookup reads its fields from.
    pub member: Value,
    // The bank that the profile's members share, or None while the profile hides it.
    pub bank: Option<u64>,
    pub others: Vec<OtherMember>,
}

#[derive(Default)]
pub(super) struct LookupCommands {
    // With the name as Mojang writes it.
    asking: Asking<(Requester, Lookup, String)>,
}

// The player of a lookup: the caller, or a name that goes through the player directory.
pub(super) enum AskedPlayer {
    Known(Player),
    Named(String),
}

// Only automatic ranks count a player without a profile, as SkyBlock level 0.
pub(super) fn needed<'a, T>(
    read: &'a Result<Read<Option<T>>, String>,
    player: &str,
) -> Result<&'a T, String> {
    match read.as_ref().map(|read| &read.found) {
        Ok(Some(profile)) => Ok(profile),
        Ok(None) => Err(format!("{player} has no SkyBlock profile.")),
        Err(text) => Err(text.clone()),
    }
}

type AnswerOf = dyn Fn(&MemberProfile, &[String]) -> Result<CommandAnswer, String> + Send;

// A command's question about a player's selected profile. The command's module gives the answer.
pub struct Lookup {
    definition: &'static Definition,
    answer: Box<AnswerOf>,
}

impl Lookup {
    // The answer also gets the filtered words.
    pub(super) fn new(
        definition: &'static Definition,
        answer: impl Fn(&MemberProfile, &[String]) -> Result<CommandAnswer, String> + Send + 'static,
    ) -> Self {
        Self {
            definition,
            answer: Box::new(answer),
        }
    }

    // For an answer that is only a line in the game.
    pub(super) fn line(
        definition: &'static Definition,
        line: impl Fn(&MemberProfile) -> Result<String, String> + Send + 'static,
    ) -> Self {
        Self::new(definition, move |profile, _| {
            line(profile).map(CommandAnswer::in_game)
        })
    }
}

// The text comes plain, and the card escapes the names in it.
pub(super) fn failure(definition: &Definition, text: String) -> CommandAnswer {
    let shown = OutsideText::from(&text).to_string();
    let card = commands::failure_card(definition.title, &shown);
    CommandAnswer::new(text, card)
}

impl Core {
    // Without a name, the player is the caller. Err for a member without a link.
    pub(super) fn asked_player(
        &self,
        definition: &Definition,
        argument: Option<String>,
        caller: Caller,
    ) -> Result<AskedPlayer, String> {
        if let Some(name) = argument {
            return Ok(AskedPlayer::Named(name));
        }
        match caller {
            // In the game, the author's lookup already found the author.
            Caller::Game(author) => Ok(AskedPlayer::Known(author)),
            Caller::Discord(member) => (self.links.of_discord(member))
                .map(|link| {
                    AskedPlayer::Known(Player {
                        uuid: link.uuid,
                        name: self.link_name(link),
                    })
                })
                .ok_or_else(|| {
                    format!(
                        "Name a player, for example {} PolarBlunk, or link your Minecraft account with /link.",
                        commands::example(definition, self.settings.command_prefix())
                    )
                }),
        }
    }

    pub(super) fn start_lookup(
        &mut self,
        lookup: Lookup,
        invocation: Invocation,
        now: Instant,
    ) -> Vec<Action> {
        let argument = invocation.argument();
        let requester = invocation.requester;
        let definition = lookup.definition;
        let player = match self.asked_player(definition, argument, invocation.caller) {
            Ok(player) => player,
            Err(text) => return self.lookup_failure(definition, requester, text),
        };
        if !self.settings.lookups() {
            return self.lookup_failure(definition, requester, NO_API_KEY.into());
        }
        self.run_player_command(
            definition,
            requester,
            player,
            PlayerCommand::Lookup(lookup),
            now,
        )
    }

    pub(super) fn look_up(
        &mut self,
        requester: Requester,
        lookup: Lookup,
        Player { uuid, name }: Player,
        now: Instant,
    ) -> Vec<Action> {
        let entry = (requester, lookup, name.plain().to_string());
        self.lookup_commands.asking.push(uuid, entry);
        self.ask_hypixel(Question::Profile(uuid), now)
    }

    pub(super) fn lookup_failure(
        &mut self,
        definition: &Definition,
        requester: Requester,
        text: String,
    ) -> Vec<Action> {
        self.answer(requester, failure(definition, text))
    }

    // When Hypixel gave the data of an answer, or None while it is fresh, because the time of the
    // message says it then.
    pub(super) fn old_read(&self, read_at: Instant, now: Instant) -> Option<SystemTime> {
        (now - read_at >= OLD_READ).then(|| self.wall_time(read_at))
    }

    pub(super) fn lookup_answered(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<Profile>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let at = (read.as_ref().ok()).and_then(|read| self.old_read(read.at, now));
        let mut actions = Vec::new();
        for (requester, lookup, player) in self.lookup_commands.asking.collect(uuid) {
            let profile = needed(read, &player).map(|found| MemberProfile {
                player,
                profile: found.name.clone(),
                member: found.member.clone(),
                bank: found.bank,
                others: found.others.clone(),
            });
            let words = self.settings.filtered_words();
            let answer = (profile.and_then(|profile| (lookup.answer)(&profile, words)))
                .unwrap_or_else(|text| failure(lookup.definition, text));
            actions.extend(self.answer(requester, answer.read_at(at)));
        }
        actions
    }
}
