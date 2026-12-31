use std::time::{Instant, SystemTime};

use serde_json::Value;

use super::answer_style::and_list;
use super::asking::Asking;
use super::bold::{on_discord, without_bold};
use super::commands::player_commands::PlayerCommand;
use super::commands::{self, Definition, Invocation};
use super::data_ages::{DataAge, DataTime, or_old};
use super::directory::Player;
use super::discord_text::OutsideText;
use super::gains::{Count, GainWaits, NumberReader};
use super::in_game::GameLine;
use super::player_api::{ActiveProfiles, ListedProfile, OtherMember, Profile};
use super::questions::{PlayerRead, Question};
use super::{
    Action, Caller, Cause, CommandAnswer, Core, PlayerUuid, ProfileId, Requester, Settings,
};

pub(super) const NO_API_KEY: &str =
    "Lookups need a Hypixel key. The person who hosts the bridge can set one.";

// A player's data on one profile, for a lookup.
pub struct MemberProfile {
    pub uuid: PlayerUuid,
    // As Mojang writes the name.
    pub player: String,
    pub profile: String,
    // None for an answer without a valid one.
    pub id: Option<ProfileId>,
    // The member's object in Hypixel's profile, which each lookup reads its fields from.
    pub member: Value,
    // The bank that the profile's members share, or None while the profile hides it.
    pub bank: Option<u64>,
    pub bought_minion_slots: u64,
    pub others: Vec<OtherMember>,
    // All the player's profiles, in the order in which a list shows them.
    pub listed: Vec<ListedProfile>,
    // When Hypixel gave the profile. Other data of the answer can be older.
    pub read_at: Instant,
    // None while the data is fresh.
    pub age: Option<DataAge>,
}

impl MemberProfile {
    // Whether guild chat shows the whole line of an answer on both tries, with what it ends with
    // when the data is old.
    pub(super) fn line_fits(&self, line: &str, settings: &Settings) -> bool {
        let ending = self.age.map_or_else(String::new, |age| age.ending());
        GameLine::fits_twice(&(without_bold(line) + &ending), settings.filtered_words())
    }

    // Whether the data stands in for a failed read.
    pub(super) fn stands_in(&self) -> bool {
        self.age.is_some_and(|age| age.stands_in())
    }
}

#[derive(Default)]
pub(super) struct LookupCommands {
    pub(super) seen: commands::seen::SeenCommands,
    pub(super) guild_of: commands::guild_of::GuildOfCommands,
    pub(super) commissions: commands::commissions::CommissionsCommands,
    pub(super) nucleus: commands::nucleus::NucleusCommands,
    pub(super) guild_by_name: commands::guild_by_name::GuildByNameCommands,
    pub(super) garden: commands::garden::GardenCommands,
    pub(super) bingo: commands::bingo::BingoCommands,
    // With the name as Mojang writes it.
    asking: Asking<(Requester, Lookup, String)>,
    pub(super) gain_waits: GainWaits,
}

// The player of a lookup: the caller, or a name that goes through the player directory.
pub(super) enum AskedPlayer {
    Known(Player),
    Named(String),
}

// Only automatic ranks count a player without a profile, as SkyBlock level 0.
pub(super) fn needed<'a, T>(
    found: Result<&'a Option<T>, &str>,
    player: &str,
) -> Result<&'a T, String> {
    match found {
        Ok(Some(profile)) => Ok(profile),
        Ok(None) => Err(format!("{player} has no SkyBlock profile.")),
        Err(text) => Err(text.into()),
    }
}

// The profile with this name, or the selected one without a name.
pub(super) fn asked_profile<'a>(
    active: &'a ActiveProfiles,
    player: &str,
    name: Option<&str>,
) -> Result<&'a Profile, String> {
    let Some(name) = name else {
        return Ok(active.selected_or_first());
    };
    active.named(name).ok_or_else(|| {
        let others = active.listed().into_iter().map(|profile| profile.name);
        let others = and_list(&others.collect::<Vec<_>>());
        format!("{player} has no profile {name}, only {others}.")
    })
}

type AnswerOf =
    dyn Fn(&MemberProfile, &[Count], &Settings, SystemTime) -> Result<CommandAnswer, String> + Send;

// A command's question about a player's profile. The command's module gives the answer.
pub struct Lookup {
    definition: &'static Definition,
    answer: Box<AnswerOf>,
    // The numbers that show a gain, or None for a command without one.
    pub(super) gains: Option<NumberReader>,
    // The name of the profile, or None for the selected one.
    profile: Option<&'static str>,
    // When Hypixel gave other data that the answer shows too.
    other_data_at: Option<DataTime>,
}

impl Lookup {
    // The answer also gets the settings, such as the filtered words, and the time.
    pub(super) fn new(
        definition: &'static Definition,
        answer: impl Fn(&MemberProfile, &Settings, SystemTime) -> Result<CommandAnswer, String>
        + Send
        + 'static,
    ) -> Self {
        Self {
            definition,
            answer: Box::new(move |profile, _, settings, wall| answer(profile, settings, wall)),
            gains: None,
            profile: None,
            other_data_at: None,
        }
    }

    pub(super) fn with_profile(mut self, name: Option<&'static str>) -> Self {
        self.profile = name;
        self
    }

    pub(super) fn with_other_data_at(mut self, at: Option<DataTime>) -> Self {
        self.other_data_at = at;
        self
    }

    // For an answer that is only a line in the game.
    pub(super) fn line(
        definition: &'static Definition,
        line: impl Fn(&MemberProfile) -> Result<String, String> + Send + 'static,
    ) -> Self {
        Self::new(definition, move |profile, _, _| {
            line(profile).map(CommandAnswer::in_game)
        })
    }

    // The same for a line that shows these numbers of the profile with their gains.
    pub(super) fn with_gains<const N: usize>(
        definition: &'static Definition,
        numbers: impl Fn(&Value) -> [Option<u64>; N] + Send + Sync + 'static,
        line: impl Fn(&MemberProfile, [Count; N]) -> Result<String, String> + Send + 'static,
    ) -> Self {
        Self::with_gains_and_time(definition, numbers, move |profile, counts, _| {
            line(profile, counts)
        })
    }

    // When the line is too long with the gains, the game gets it without any, because one number
    // without its gain would look unchanged.
    pub(super) fn with_gains_and_time<const N: usize>(
        definition: &'static Definition,
        numbers: impl Fn(&Value) -> [Option<u64>; N] + Send + Sync + 'static,
        line: impl Fn(&MemberProfile, [Count; N], SystemTime) -> Result<String, String> + Send + 'static,
    ) -> Self {
        let answer = move |profile: &MemberProfile, counts: &[Count], settings: &Settings, wall| {
            let counts: [Count; N] = counts.try_into().expect("a count for each number");
            let whole = line(profile, counts, wall)?;
            if profile.line_fits(&whole, settings) {
                return Ok(CommandAnswer::in_game(whole));
            }
            let counts = counts.map(|count| Count::without_gain(count.number));
            let short = line(profile, counts, wall)?;
            Ok(CommandAnswer::in_game(short).posted_as(on_discord(&whole)))
        };
        Self {
            definition,
            answer: Box::new(answer),
            gains: Some(NumberReader::new(numbers)),
            profile: None,
            other_data_at: None,
        }
    }

    pub(super) fn answer(
        &self,
        profile: &MemberProfile,
        counts: &[Count],
        settings: &Settings,
        wall: SystemTime,
    ) -> CommandAnswer {
        (self.answer)(profile, counts, settings, wall)
            .unwrap_or_else(|text| failure(self.definition, text))
            .read_at(profile.age)
    }
}

// The text comes plain, and the card escapes the names in it.
pub(super) fn failure(definition: &Definition, text: String) -> CommandAnswer {
    let shown = OutsideText::from(&text).to_string();
    let card = commands::failure_card(definition.title, &shown);
    CommandAnswer::new(text, card)
}

impl Core {
    // Without a name, or with the word me, the player is the caller. No Minecraft name of today is
    // that short. Err for a caller without a link.
    pub(super) fn asked_player(
        &self,
        definition: &Definition,
        invocation: &Invocation,
    ) -> Result<AskedPlayer, String> {
        match invocation.named_player() {
            Some(AskedPlayer::Named(name)) if name.eq_ignore_ascii_case("me") => {}
            Some(asked) => return Ok(asked),
            None => {}
        }
        let caller = self.player_of_caller(&invocation.caller);
        caller.map(AskedPlayer::Known).ok_or_else(|| {
            let mut arguments = definition.arguments.iter();
            let item = if arguments.any(|argument| argument.name == "item") {
                " Mithril"
            } else {
                ""
            };
            format!(
                "Name a player, for example {} PolarBlunk{item}, or link your Minecraft account with /link.",
                commands::example(definition, self.settings.command_prefix())
            )
        })
    }

    // None for a member without a link.
    pub(super) fn player_of_caller(&self, caller: &Caller) -> Option<Player> {
        match caller {
            // In the game, the author's lookup already found the author.
            Caller::Game(author) => Some(author.clone()),
            Caller::Discord(member) => {
                (self.links.of_discord(*member)).map(|link| self.player_of_link(link))
            }
        }
    }

    pub(super) fn start_lookup(
        &mut self,
        mut lookup: Lookup,
        invocation: Invocation,
        now: Instant,
    ) -> Vec<Action> {
        lookup.profile = invocation.profile;
        let definition = lookup.definition;
        self.start_player_command(
            definition,
            invocation,
            PlayerCommand::Lookup(lookup),
            true,
            now,
        )
    }

    pub(super) fn look_up(
        &mut self,
        requester: Requester,
        lookup: Lookup,
        Player { uuid, name }: Player,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let entry = (requester, lookup, name.plain().to_string());
        self.lookup_commands.asking.push(uuid, entry);
        self.ask_hypixel(Question::Profile(uuid), cause, now)
    }

    pub(super) fn lookup_failure(
        &mut self,
        definition: &Definition,
        requester: Requester,
        text: String,
    ) -> Vec<Action> {
        self.answer(requester, failure(definition, text))
    }

    pub(super) fn lookup_answered(
        &mut self,
        uuid: PlayerUuid,
        read: &PlayerRead<Option<ActiveProfiles>>,
        now: Instant,
    ) -> Vec<Action> {
        let data = or_old(read);
        let mut actions = Vec::new();
        for (requester, lookup, player) in self.lookup_commands.asking.collect(uuid) {
            let found = needed(data.map(|(found, _)| found), &player).and_then(|active| {
                let found = asked_profile(active, &player, lookup.profile)?;
                Ok((active, found))
            });
            // An answer is as old as its oldest data. Without a profile, it shows no other data.
            let other = lookup.other_data_at.filter(|_| found.is_ok());
            let time = (data.ok()).map(|(_, time)| other.map_or(time, |other| time.older(other)));
            let age = time.and_then(|time| self.data_age(time, now));
            let profile = found.map(|(active, found)| MemberProfile {
                uuid,
                player,
                profile: found.name.clone(),
                id: found.id,
                member: found.member.clone(),
                bank: found.bank,
                bought_minion_slots: found.bought_minion_slots,
                others: found.others.clone(),
                listed: active.listed(),
                read_at: data.map_or(now, |(_, time)| time.at),
                age,
            });
            actions.extend(match profile {
                Ok(profile) => self.answer_with_gains(requester, lookup, profile, now),
                Err(text) => {
                    let answer = failure(lookup.definition, text).read_at(age);
                    self.answer(requester, answer)
                }
            });
        }
        actions
    }
}
