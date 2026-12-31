use std::sync::Arc;
use std::time::{Instant, SystemTime};

use serde_json::Value;

use super::answer_style::and_list;
use super::asking::Asking;
use super::bold::without_bold;
use super::commands::player_commands::PlayerCommand;
use super::commands::skyblock::Answer;
use super::commands::{self, Definition, Invocation};
use super::data_ages::{DataAge, DataTime, or_old};
use super::directory::Player;
use super::discord_text::OutsideText;
use super::gains::{Count, GainWaits, Numbers, NumbersNow, Records, line_and_text};
use super::in_game::GameLine;
use super::player_api::{
    ActiveProfiles, ListedProfile, OtherMember, Profile, Profiles, profiles_of,
};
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
    pub(super) fn line_fits(&self, line: &str, settings: &Settings) -> bool {
        line_fits(line, self.age, settings)
    }

    // Whether the data stands in for a failed read.
    pub(super) fn stands_in(&self) -> bool {
        self.age.is_some_and(|age| age.stands_in())
    }
}

// Whether guild chat shows the whole line of an answer on both tries, with what it ends with when
// the data is old.
pub(super) fn line_fits(line: &str, age: Option<DataAge>, settings: &Settings) -> bool {
    let ending = age.map_or_else(String::new, |age| age.ending());
    GameLine::fits_twice(&(without_bold(line) + &ending), settings.filtered_words())
}

// An answer that is only a line with these counts.
fn line_with_gains<const N: usize>(
    counts: &[Count],
    age: Option<DataAge>,
    settings: &Settings,
    line: impl Fn([Count; N]) -> Answer,
) -> Result<CommandAnswer, String> {
    let fits = |line: &str| line_fits(line, age, settings);
    let line = |counts: &[Count]| line(counts.try_into().expect("a count for each number"));
    let (line, text) = line_and_text(counts, fits, line)?;
    Ok(CommandAnswer::in_game(line).posted_as(text))
}

// What the numbers of an answer come from.
#[derive(Clone, Copy)]
pub(super) struct ProfileData<'a> {
    pub member: &'a Value,
    pub bank: Option<u64>,
    pub others: &'a [OtherMember],
}

// The one number with a gain of an answer about other data than the profile.
pub(super) struct OtherCount {
    pub player: PlayerUuid,
    pub number: Option<u64>,
    pub records: Records,
    // When Hypixel gave the number. Other data of the answer can be older.
    pub read_at: Instant,
    // Of the whole answer.
    pub age: Option<DataAge>,
}

type NumbersOf = dyn Fn(ProfileData) -> Numbers + Send + Sync;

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
    // Reads the numbers that show a gain. One reader takes them from the answer and from the
    // records, so both count alike. None for a command without a gain.
    numbers: Option<Arc<NumbersOf>>,
    // Whether the numbers can fall, as coins do.
    falls: bool,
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
            numbers: None,
            falls: false,
            profile: None,
            other_data_at: None,
        }
    }

    pub(super) fn with_profile(mut self, name: Option<&'static str>) -> Self {
        self.profile = name;
        self
    }

    pub(super) fn with_falling_numbers(mut self) -> Self {
        self.falls = true;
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

    pub(super) fn with_gains_and_time<const N: usize>(
        definition: &'static Definition,
        numbers: impl Fn(&Value) -> [Option<u64>; N] + Send + Sync + 'static,
        line: impl Fn(&MemberProfile, [Count; N], SystemTime) -> Result<String, String> + Send + 'static,
    ) -> Self {
        let numbers = move |data: ProfileData| numbers(data.member);
        Self::with_profile_gains(definition, numbers, move |profile, counts, _, wall| {
            line(profile, counts, wall)
        })
    }

    // The same for numbers that are not only in the member's object.
    pub(super) fn with_profile_gains<const N: usize>(
        definition: &'static Definition,
        numbers: impl Fn(ProfileData) -> [Option<u64>; N] + Send + Sync + 'static,
        line: impl Fn(&MemberProfile, [Count; N], &Settings, SystemTime) -> Answer + Send + 'static,
    ) -> Self {
        Self::with_counts(
            definition,
            move |data| numbers(data).into(),
            move |profile, counts, settings, wall| {
                line_with_gains(counts, profile.age, settings, |counts| {
                    line(profile, counts, settings, wall)
                })
            },
        )
    }

    // The same for an answer that is more than such a line, with a count for each number.
    pub(super) fn with_counts(
        definition: &'static Definition,
        numbers: impl Fn(ProfileData) -> Numbers + Send + Sync + 'static,
        answer: impl Fn(
            &MemberProfile,
            &[Count],
            &Settings,
            SystemTime,
        ) -> Result<CommandAnswer, String>
        + Send
        + 'static,
    ) -> Self {
        Self {
            definition,
            answer: Box::new(answer),
            numbers: Some(Arc::new(numbers)),
            falls: false,
            profile: None,
            other_data_at: None,
        }
    }

    fn answer(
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

    // An answer with data of this age that is only a line with these counts.
    pub(super) fn answer_line_with_gains<const N: usize>(
        &mut self,
        requester: Requester,
        definition: &Definition,
        age: Option<DataAge>,
        counts: &[Count],
        // What only a bridge channel shows, below the line.
        detail: Option<&str>,
        line: impl Fn([Count; N]) -> Answer,
    ) -> Vec<Action> {
        let answer = line_with_gains(counts, age, &self.settings, line)
            .unwrap_or_else(|text| failure(definition, text));
        let answer = match detail {
            Some(detail) => answer.with_detail(detail),
            None => answer,
        };
        self.answer(requester, answer.read_at(age))
    }

    // An answer that is only a line with one count, which `earlier` reads out of a record.
    pub(super) fn answer_other_count(
        &mut self,
        requester: Requester,
        definition: &'static Definition,
        data: OtherCount,
        earlier: impl Fn(&str) -> Option<u64> + Send + Sync + 'static,
        now: Instant,
        line: impl Fn(Count) -> Answer + Send + 'static,
    ) -> Vec<Action> {
        let OtherCount {
            player,
            number,
            records,
            read_at,
            age,
        } = data;
        let shown = NumbersNow {
            player,
            numbers: vec![number],
            falls: false,
            records: Some(records),
            read_at,
        };
        let earlier = move |record: &str| Some(vec![earlier(record)]);
        self.with_earlier(shown, earlier, now, move |core, counts, _| {
            core.answer_line_with_gains(requester, definition, age, counts, None, |[count]| {
                line(count)
            })
        })
    }

    fn answer_lookup(
        &mut self,
        requester: Requester,
        lookup: Lookup,
        profile: MemberProfile,
        now: Instant,
    ) -> Vec<Action> {
        let numbers = lookup.numbers.clone();
        let data = ProfileData {
            member: &profile.member,
            bank: profile.bank,
            others: &profile.others,
        };
        let player = profile.uuid;
        let shown = NumbersNow {
            player,
            numbers: (numbers.as_ref()).map_or_else(Vec::new, |numbers| numbers(data)),
            falls: lookup.falls,
            records: profile.id.map(|id| Records::Profile(player, id)),
            read_at: profile.read_at,
        };
        let earlier = move |record: &str| {
            let Profiles::Found(found) = profiles_of(record, player) else {
                return None;
            };
            let Profile {
                member,
                bank,
                others,
                ..
            } = found.selected_or_first();
            let data = ProfileData {
                member,
                bank: *bank,
                others,
            };
            Some(numbers.as_ref()?(data))
        };
        self.with_earlier(shown, earlier, now, move |core, counts, now| {
            let wall = core.wall_time(now);
            let answer = lookup.answer(&profile, counts, &core.settings, wall);
            core.answer(requester, answer)
        })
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
                Ok(profile) => self.answer_lookup(requester, lookup, profile, now),
                Err(text) => {
                    let answer = failure(lookup.definition, text).read_at(age);
                    self.answer(requester, answer)
                }
            });
        }
        actions
    }
}
