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
use super::fetches::unavailable;
use super::gains::{Count, GainWaits, Numbers, NumbersNow, Records, line_and_text};
use super::in_game::GameLine;
use super::other_counts::{AskedProfile, OtherCounts, ProfileCount};
use super::player_api::{
    Achievements, ActiveProfiles, ListedProfile, OtherMember, Profile, Profiles, profiles_of,
};
use super::questions::{PlayerRead, Question};
use super::{
    Action, Cause, CommandAnswer, Core, Fetch, PlayerUuid, ProfileId, Requester, Settings,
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
    // Only for a lookup `with_achievements`, when it shows something of them.
    pub(super) achievements: Option<Achievements>,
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

type NumbersOf = dyn Fn(ProfileData) -> Numbers + Send + Sync;

#[derive(Default)]
pub(super) struct LookupCommands {
    pub(super) seen: commands::seen::SeenCommands,
    pub(super) guild_of: commands::guild_of::GuildOfCommands,
    pub(super) guild_by_name: commands::guild_by_name::GuildByNameCommands,
    pub(super) bingo: commands::bingo::BingoCommands,
    asking: Asking<Asked>,
    // The lookups that ask for the achievements before the profiles.
    asking_achievements: Asking<Asked>,
    pub(super) other_counts: OtherCounts,
    pub(super) gain_waits: GainWaits,
}

// A lookup that waits for an answer from Hypixel.
struct Asked {
    requester: Requester,
    lookup: Lookup,
    // As Mojang writes the name.
    player: String,
    // Of every request that the lookup needs.
    cause: Cause,
    achievements: Option<(Achievements, DataTime)>,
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

enum Shows {
    Profile(Box<AnswerOf>),
    // A count of other data of the profile. It gets the names of the player and the profile.
    ProfileCount(Box<dyn FnOnce(String, String) -> ProfileCount + Send>),
}

// A command's question about a player's profile. The command's module gives the answer.
pub struct Lookup {
    definition: &'static Definition,
    shows: Shows,
    // Reads the numbers that show a gain. One reader takes them from the answer and from the
    // records, so both count alike. None for a command without a gain.
    numbers: Option<Arc<NumbersOf>>,
    // Whether the numbers can fall, as coins do.
    falls: bool,
    // The name of the profile, or None for the selected one.
    profile: Option<&'static str>,
    // Whether the answer shows something of the achievements. None for a lookup that does not ask
    // for them.
    shown_achievements: Option<fn(&Achievements) -> bool>,
}

// The same once the profile is known.
struct ProfileAnswer {
    definition: &'static Definition,
    answer: Box<AnswerOf>,
    numbers: Option<Arc<NumbersOf>>,
    falls: bool,
}

impl Lookup {
    // The answer also gets the settings, such as the filtered words, and the time.
    pub(super) fn new(
        definition: &'static Definition,
        answer: impl Fn(&MemberProfile, &Settings, SystemTime) -> Result<CommandAnswer, String>
        + Send
        + 'static,
    ) -> Self {
        let answer = move |profile: &MemberProfile, _: &[Count], settings: &Settings, wall| {
            answer(profile, settings, wall)
        };
        Self::of(definition, Shows::Profile(Box::new(answer)), None)
    }

    // For a line with a count that the profile itself does not have.
    pub(super) fn of_profile_count(
        definition: &'static Definition,
        count: impl FnOnce(String, String) -> ProfileCount + Send + 'static,
    ) -> Self {
        Self::of(definition, Shows::ProfileCount(Box::new(count)), None)
    }

    fn of(definition: &'static Definition, shows: Shows, numbers: Option<Arc<NumbersOf>>) -> Self {
        Self {
            definition,
            shows,
            numbers,
            falls: false,
            profile: None,
            shown_achievements: None,
        }
    }

    pub(super) fn with_falling_numbers(mut self) -> Self {
        self.falls = true;
        self
    }

    // Without the achievements, the answer still has the rest. They count for its age only when it
    // shows something of them.
    pub(super) fn with_achievements(mut self, shown: fn(&Achievements) -> bool) -> Self {
        self.shown_achievements = Some(shown);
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
        let shows = Shows::Profile(Box::new(answer));
        Self::of(definition, shows, Some(Arc::new(numbers)))
    }
}

impl ProfileAnswer {
    fn text(
        &self,
        profile: &MemberProfile,
        counts: &[Count],
        core: &Core,
        wall: SystemTime,
    ) -> CommandAnswer {
        (self.answer)(profile, counts, &core.settings, wall)
            .unwrap_or_else(|text| core.failure(self.definition, text))
            .read_at(profile.age)
    }
}

impl Core {
    // The text comes plain, and the card escapes the names in it.
    pub(super) fn failure(&self, definition: &Definition, text: String) -> CommandAnswer {
        let shown = OutsideText::from(&text).to_string();
        CommandAnswer::new(text, self.command_refusal(definition, &shown))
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
        let asked = Asked {
            requester,
            lookup,
            player: name.plain().to_string(),
            cause: cause.clone(),
            achievements: None,
        };
        if asked.lookup.shown_achievements.is_none() {
            return self.ask_profiles(uuid, asked, now);
        }
        self.lookup_commands.asking_achievements.push(uuid, asked);
        self.ask_hypixel(Question::Achievements(uuid), cause, now)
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
            .unwrap_or_else(|text| self.failure(definition, text));
        let answer = match detail {
            Some(detail) => answer.with_detail(detail),
            None => answer,
        };
        self.answer(requester, answer.read_at(age))
    }

    fn answer_profile(
        &mut self,
        requester: Requester,
        shown: ProfileAnswer,
        profile: MemberProfile,
        now: Instant,
    ) -> Vec<Action> {
        let numbers = shown.numbers.clone();
        let data = ProfileData {
            member: &profile.member,
            bank: profile.bank,
            others: &profile.others,
        };
        let player = profile.uuid;
        let now_shown = NumbersNow {
            player,
            numbers: (numbers.as_ref()).map_or_else(Vec::new, |numbers| numbers(data)),
            falls: shown.falls,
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
        self.with_earlier(now_shown, earlier, now, move |core, counts, now| {
            let wall = core.wall_time(now);
            let answer = shown.text(&profile, counts, core, wall);
            core.answer(requester, answer)
        })
    }

    pub(super) fn lookup_failure(
        &mut self,
        definition: &Definition,
        requester: Requester,
        text: String,
    ) -> Vec<Action> {
        self.answer(requester, self.failure(definition, text))
    }

    // For the lookups that show what Hypixel counts over all the player's profiles.
    pub(super) fn achievements_read(
        &mut self,
        uuid: PlayerUuid,
        read: &PlayerRead<Achievements>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = self.achievement_counts_read(uuid, read, now);
        // An answer does without them after a failed read, and has the rest.
        let found = or_old(read).ok();
        for mut asked in self.lookup_commands.asking_achievements.collect(uuid) {
            let shown = asked.lookup.shown_achievements;
            asked.achievements = found
                .filter(|(found, _)| shown.is_some_and(|shown| shown(found)))
                .map(|(found, time)| (*found, time));
            actions.extend(self.ask_profiles(uuid, asked, now));
        }
        actions
    }

    fn ask_profiles(&mut self, uuid: PlayerUuid, asked: Asked, now: Instant) -> Vec<Action> {
        let cause = asked.cause.clone();
        self.lookup_commands.asking.push(uuid, asked);
        self.ask_hypixel(Question::Profile(uuid), cause, now)
    }

    pub(super) fn lookup_answered(
        &mut self,
        uuid: PlayerUuid,
        read: &PlayerRead<Option<ActiveProfiles>>,
        now: Instant,
    ) -> Vec<Action> {
        let data = or_old(read);
        let read_at = data.map_or(now.into(), |(_, time)| time);
        let mut actions = Vec::new();
        for asked in self.lookup_commands.asking.collect(uuid) {
            let found = needed(data.map(|(found, _)| found), &asked.player).and_then(|active| {
                let found = asked_profile(active, &asked.player, asked.lookup.profile)?;
                Ok((active, found))
            });
            actions.extend(match found {
                Ok((active, found)) => self.profile_found(uuid, asked, active, found, read_at, now),
                // It shows no other data, so only the age of the profiles counts.
                Err(text) => {
                    let age = self.data_age(read_at, now);
                    let answer = self.failure(asked.lookup.definition, text).read_at(age);
                    self.answer(asked.requester, answer)
                }
            });
        }
        actions
    }

    fn profile_found(
        &mut self,
        uuid: PlayerUuid,
        asked: Asked,
        active: &ActiveProfiles,
        found: &Profile,
        read_at: DataTime,
        now: Instant,
    ) -> Vec<Action> {
        let Asked {
            requester,
            lookup,
            player,
            cause,
            achievements,
        } = asked;
        let definition = lookup.definition;
        let answer = match lookup.shows {
            Shows::Profile(answer) => answer,
            Shows::ProfileCount(count) => {
                let Some(id) = found.id else {
                    let text = unavailable(&Fetch::Profiles(uuid));
                    return self.lookup_failure(definition, requester, text);
                };
                let profile = AskedProfile {
                    player: uuid,
                    id,
                    read_at,
                };
                let count = count(player, found.name.clone());
                return self.ask_profile_count(requester, definition, profile, count, cause, now);
            }
        };
        let time = read_at.with(achievements.map(|(_, time)| time));
        let profile = MemberProfile {
            uuid,
            player,
            profile: found.name.clone(),
            id: found.id,
            member: found.member.clone(),
            bank: found.bank,
            bought_minion_slots: found.bought_minion_slots,
            others: found.others.clone(),
            listed: active.listed(),
            achievements: achievements.map(|(found, _)| found),
            read_at: read_at.at,
            age: self.data_age(time, now),
        };
        let shown = ProfileAnswer {
            definition,
            answer,
            numbers: lookup.numbers,
            falls: lookup.falls,
        };
        self.answer_profile(requester, shown, profile, now)
    }
}
