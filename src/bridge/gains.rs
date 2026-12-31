// The gain of up to 7 days that a stat command shows after a number, as in "380 (+1)". The earlier
// numbers come from the player history, so the answer waits for its worker.
use std::fmt;
use std::iter::{Sum, repeat};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use super::answer_style::thousands;
use super::bold::bold;
use super::lookup_answers::{Lookup, MemberProfile};
use super::player_api::{Profiles, profiles_of};
use super::{Action, Core, PlayerUuid, ProfileId, Requester};

const WEEK: Duration = Duration::from_secs(7 * 86_400);

// The gain is an extra, so a slow disk must not hold the answer for longer.
const WAIT: Duration = Duration::from_secs(1);

// In the order of the command. None for a field that is missing.
pub type Numbers = Vec<Option<u64>>;

// Reads the numbers of a command that show a gain out of a member's object in Hypixel's profile.
// One reader takes them from the answer and from the records, so both count alike.
#[derive(Clone)]
pub(super) struct NumberReader(Arc<dyn Fn(&Value) -> Numbers + Send + Sync>);

impl NumberReader {
    pub fn new<const N: usize>(
        read: impl Fn(&Value) -> [Option<u64>; N] + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(move |member| read(member).into()))
    }

    pub fn read(&self, member: &Value) -> Numbers {
        (self.0)(member)
    }
}

impl fmt::Debug for NumberReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NumberReader")
    }
}

impl PartialEq for NumberReader {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

// A number of an answer, and what it was before. It shows with its gain, without bold.
#[derive(Clone, Copy)]
pub(super) struct Count {
    pub number: u64,
    // None when no record of the 7 days has it.
    before: Option<u64>,
}

impl Count {
    pub fn without_gain(number: u64) -> Self {
        let before = None;
        Self { number, before }
    }

    // With the number in bold and the gain without.
    pub fn bold(self) -> String {
        bold(thousands(self.number)) + &self.gain()
    }

    fn gain(self) -> String {
        (self.before)
            .and_then(|before| self.number.checked_sub(before))
            .filter(|gain| *gain > 0)
            .map_or_else(String::new, |gain| format!(" (+{})", thousands(gain)))
    }
}

impl fmt::Display for Count {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", thousands(self.number), self.gain())
    }
}

// For counts of one object, which a record has together or not at all.
impl Sum for Count {
    fn sum<I: Iterator<Item = Self>>(counts: I) -> Self {
        let start = Self {
            number: 0,
            before: Some(0),
        };
        counts.fold(start, |sum, count| Self {
            number: sum.number + count.number,
            before: sum.before.zip(count.before).map(|(sum, count)| sum + count),
        })
    }
}

// What the player history has to find for an answer.
#[derive(Debug, Clone, PartialEq)]
pub struct GainQuestion {
    // Two questions about one player can wait at the same time.
    pub id: u64,
    pub player: PlayerUuid,
    pub profile: ProfileId,
    // A record counts when Hypixel still gave it then or later.
    pub since: SystemTime,
    // The answer goes out then without gains.
    pub until: Instant,
    reader: NumberReader,
    // Those of the answer.
    numbers: Numbers,
}

impl GainQuestion {
    // Each number from the first record that has it. The records are JSON, the oldest first. Each
    // one takes time to read, so this stops once it has all that can show a gain.
    pub fn earlier<E>(
        &self,
        mut records: impl Iterator<Item = Result<String, E>>,
    ) -> Result<Numbers, E> {
        let mut found: Numbers = vec![None; self.numbers.len()];
        let misses = |found: &Numbers| {
            (self.numbers.iter().zip(found))
                .any(|(number, found)| number.is_some_and(|number| number > 0) && found.is_none())
        };
        while misses(&found)
            && let Some(record) = records.next().transpose()?
        {
            let Profiles::Found(profiles) = profiles_of(&record, self.player) else {
                continue;
            };
            let numbers = self.reader.read(&profiles.selected_or_first().member);
            for (found, number) in found.iter_mut().zip(numbers) {
                *found = found.or(number);
            }
        }
        Ok(found)
    }
}

// An answer that waits for the player history.
struct WaitingAnswer {
    question: u64,
    // It goes out then without gains.
    until: Instant,
    requester: Requester,
    lookup: Lookup,
    profile: MemberProfile,
    numbers: Numbers,
}

#[derive(Default)]
pub(super) struct GainWaits {
    answers: Vec<WaitingAnswer>,
    last_question: u64,
}

impl Core {
    // The answer goes out at once when none of its numbers can have a gain.
    pub(super) fn answer_with_gains(
        &mut self,
        requester: Requester,
        lookup: Lookup,
        profile: MemberProfile,
        now: Instant,
    ) -> Vec<Action> {
        let reader = lookup.gains.clone();
        let numbers =
            (reader.as_ref()).map_or_else(Vec::new, |reader| reader.read(&profile.member));
        let any = numbers.iter().flatten().any(|number| *number > 0);
        let waits = &mut self.lookup_commands.gain_waits;
        let question = waits.last_question + 1;
        let waiting = WaitingAnswer {
            question,
            until: now + WAIT,
            requester,
            lookup,
            profile,
            numbers,
        };
        let (Some(reader), Some(id), true) = (reader, waiting.profile.id, any) else {
            return self.answer_after_wait(waiting, vec![], now);
        };
        waits.last_question = question;
        let (player, read_at) = (waiting.profile.uuid, waiting.profile.read_at);
        let until = waiting.until;
        let numbers = waiting.numbers.clone();
        waits.answers.push(waiting);
        vec![Action::ReadPlayerHistory(GainQuestion {
            id: question,
            player,
            profile: id,
            since: self.wall_time(read_at) - WEEK,
            until,
            reader,
            numbers,
        })]
    }

    // An answer that no longer waits went out already.
    pub(super) fn player_history_read(
        &mut self,
        question: u64,
        earlier: Option<Numbers>,
        now: Instant,
    ) -> Vec<Action> {
        let answers = &mut self.lookup_commands.gain_waits.answers;
        let Some(at) = (answers.iter()).position(|waiting| waiting.question == question) else {
            return vec![];
        };
        let waiting = answers.remove(at);
        self.answer_after_wait(waiting, earlier.unwrap_or_default(), now)
    }

    pub(super) fn gains_tick(&mut self, now: Instant) -> Vec<Action> {
        let waits = &mut self.lookup_commands.gain_waits;
        let over: Vec<WaitingAnswer> = (waits.answers)
            .extract_if(.., |waiting| now >= waiting.until)
            .collect();
        (over.into_iter())
            .flat_map(|waiting| self.answer_after_wait(waiting, vec![], now))
            .collect()
    }

    fn answer_after_wait(
        &mut self,
        waiting: WaitingAnswer,
        earlier: Numbers,
        now: Instant,
    ) -> Vec<Action> {
        let counts: Vec<Count> = (waiting.numbers.into_iter())
            .zip(earlier.into_iter().chain(repeat(None)))
            .map(|(number, before)| Count {
                number: number.unwrap_or(0),
                before,
            })
            .collect();
        let wall = self.wall_time(now);
        let answer = (waiting.lookup).answer(&waiting.profile, &counts, &self.settings, wall);
        self.answer(waiting.requester, answer)
    }
}
