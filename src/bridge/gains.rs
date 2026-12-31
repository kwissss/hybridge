// The gain of up to 7 days that a stat command shows after a number, as in "380 (+1)". Coins can
// also fall, as in "3.9B (-120M)". The earlier numbers come from the player history, so the answer
// waits for its worker.
use std::fmt;
use std::iter::{Sum, repeat};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use super::answer_style::{shortened, thousands};
use super::bold::{bold, on_discord};
use super::commands::skyblock::Answer;
use super::player_records::RecordKind;
use super::{Action, Core, PlayerUuid, ProfileId};

const WEEK: Duration = Duration::from_secs(7 * 86_400);

// The gain is an extra, so a slow disk must not hold the answer for longer.
const WAIT: Duration = Duration::from_secs(1);

// In the order of the command. None for a field that is missing.
pub type Numbers = Vec<Option<u64>>;

type ReadRecord = dyn Fn(&str) -> Option<Numbers> + Send + Sync;

// Reads the numbers of an answer out of a record, or None out of one without that data.
#[derive(Clone)]
struct RecordReader(Arc<ReadRecord>);

impl fmt::Debug for RecordReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecordReader")
    }
}

impl PartialEq for RecordReader {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

// The records that hold the earlier numbers of an answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Records {
    Profile(PlayerUuid, ProfileId),
    Player(PlayerUuid),
    // Those of the profile. The player history keeps the totals beside them, and an earlier one
    // counts only when it has or lacks the bank and the museum too.
    Networth {
        player: PlayerUuid,
        profile: ProfileId,
        bank: bool,
        museum: bool,
    },
    // Of all the members of the profile.
    Museum(ProfileId),
    Garden(ProfileId),
}

impl Records {
    // The kind, the player, and the profile, as `player_records` gives them.
    pub fn key(self) -> (RecordKind, Option<PlayerUuid>, Option<ProfileId>) {
        match self {
            Self::Profile(player, profile)
            | Self::Networth {
                player, profile, ..
            } => (RecordKind::Profile, Some(player), Some(profile)),
            Self::Player(player) => (RecordKind::Player, Some(player), None),
            Self::Museum(profile) => (RecordKind::Museum, None, Some(profile)),
            Self::Garden(profile) => (RecordKind::Garden, None, Some(profile)),
        }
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

    // The same with both shortened, each on its own.
    pub fn bold_short(self) -> String {
        bold(shortened(self.number)) + &self.gain_as(shortened)
    }

    // With the space before it. Empty without a gain.
    pub fn gain(self) -> String {
        self.gain_as(thousands)
    }

    // Of coins, up or down and shortened. With the space before it, and empty without a change.
    pub fn change(self) -> String {
        let loss = (self.before).map_or(0, |before| before.saturating_sub(self.number));
        if loss == 0 {
            return self.gain_as(shortened);
        }
        format!(" (-{})", shortened(loss))
    }

    fn gain_as(self, text: fn(u64) -> String) -> String {
        (self.before)
            .and_then(|before| self.number.checked_sub(before))
            .filter(|gain| *gain > 0)
            .map_or_else(String::new, |gain| format!(" (+{})", text(gain)))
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

// The line for the game, and the text for a bridge channel, which has all the gains. When the game
// cannot show the line with them, it gets the line without any, because one number without its gain
// would look unchanged.
pub(super) fn line_and_text(
    counts: &[Count],
    game_shows: impl FnOnce(&str) -> bool,
    line: impl Fn(&[Count]) -> Answer,
) -> Result<(String, String), String> {
    let whole = line(counts)?;
    let text = on_discord(&whole);
    if game_shows(&whole) {
        return Ok((whole, text));
    }
    let without: Vec<Count> = (counts.iter())
        .map(|count| Count::without_gain(count.number))
        .collect();
    Ok((line(&without)?, text))
}

// What the player history has to find for an answer.
#[derive(Debug, Clone, PartialEq)]
pub struct GainQuestion {
    // Two questions about one player can wait at the same time.
    pub id: u64,
    pub player: PlayerUuid,
    pub records: Records,
    // A record counts when Hypixel still gave it then or later.
    pub since: SystemTime,
    // The answer goes out then without gains.
    pub until: Instant,
    reader: RecordReader,
    // Those of the answer. None for one that cannot show a gain. The total of a networth is the
    // last.
    numbers: Numbers,
}

impl GainQuestion {
    // For a networth, whether its total counts the bank and the museum.
    pub fn networth_with(&self) -> Option<[bool; 2]> {
        match self.records {
            Records::Networth { bank, museum, .. } => Some([bank, museum]),
            _ => None,
        }
    }

    // Each number from the first record that has it, without the total of a networth. The records
    // are JSON, the oldest first. Each one takes time to read, so this stops once it has all that
    // can show a gain.
    pub fn earlier<E>(
        &self,
        mut records: impl Iterator<Item = Result<String, E>>,
    ) -> Result<Numbers, E> {
        let total = usize::from(self.networth_with().is_some());
        let mut found: Numbers = vec![None; self.numbers.len() - total];
        let misses = |found: &Numbers| {
            (self.numbers.iter().zip(found))
                .any(|(number, found)| number.is_some() && found.is_none())
        };
        while misses(&found)
            && let Some(record) = records.next().transpose()?
        {
            let Some(numbers) = (self.reader.0)(&record) else {
                continue;
            };
            for (found, number) in found.iter_mut().zip(numbers) {
                *found = found.or(number);
            }
        }
        Ok(found)
    }
}

// The numbers of an answer that show a gain, and where the player history has the earlier ones.
pub(super) struct NumbersNow {
    pub player: PlayerUuid,
    pub numbers: Numbers,
    // Coins can fall to 0. A count of 0 has no gain.
    pub falls: bool,
    // None when there can be none.
    pub records: Option<Records>,
    // When Hypixel gave the numbers.
    pub read_at: Instant,
}

type AnswerWithCounts = dyn FnOnce(&mut Core, &[Count], Instant) -> Vec<Action> + Send;

// An answer that waits for the player history.
struct WaitingAnswer {
    question: u64,
    // It goes out then without gains.
    until: Instant,
    numbers: Numbers,
    answer: Box<AnswerWithCounts>,
}

#[derive(Default)]
pub(super) struct GainWaits {
    answers: Vec<WaitingAnswer>,
    last_question: u64,
}

impl Core {
    // Reads the earlier numbers with `read`, and then answers. That is at once when no number can
    // have a gain.
    pub(super) fn with_earlier(
        &mut self,
        now_shown: NumbersNow,
        read: impl Fn(&str) -> Option<Numbers> + Send + Sync + 'static,
        now: Instant,
        answer: impl FnOnce(&mut Core, &[Count], Instant) -> Vec<Action> + Send + 'static,
    ) -> Vec<Action> {
        let NumbersNow {
            player,
            mut numbers,
            falls,
            records,
            read_at,
        } = now_shown;
        if !falls {
            for number in &mut numbers {
                *number = number.filter(|number| *number > 0);
            }
        }
        let any = numbers.iter().any(Option::is_some);
        let waits = &mut self.lookup_commands.gain_waits;
        let question = waits.last_question + 1;
        let until = now + WAIT;
        let waiting = WaitingAnswer {
            question,
            until,
            numbers: numbers.clone(),
            answer: Box::new(answer),
        };
        let Some(records) = records.filter(|_| any) else {
            return self.answer_after_wait(waiting, vec![], now);
        };
        waits.last_question = question;
        waits.answers.push(waiting);
        vec![Action::ReadPlayerHistory(GainQuestion {
            id: question,
            player,
            records,
            since: self.wall_time(read_at) - WEEK,
            until,
            reader: RecordReader(Arc::new(read)),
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
        (waiting.answer)(self, &counts, now)
    }
}
