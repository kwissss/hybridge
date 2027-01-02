use std::time::Instant;

use super::chat_line::{ChatLine, ClassifiedLine, ListLine};
use super::commands::replies;
use super::guild_ranks::Rank;
use super::in_game::GameLine;
use super::{Action, Core, line_parser};

// Hypixel's one-line answers when a read has nothing to show.
const NOTHING_TO_SHOW: [&str; 3] = [
    "No one earned guild experience on the ",
    "There is no recent history to display.",
    "You do not have a MOTD!",
];

// A guild command that only reads, such as `/g members`. It knows its game line, how its framed
// answer ends, and what the answer feeds. Its lines go nowhere else.
pub(super) trait GuildRead: Send + 'static {
    // What the game line is, for the trace of its send, such as `g members`.
    fn kind(&self) -> &'static str;

    fn line(&self) -> GameLine {
        GameLine::fixed(self.kind())
    }

    // Whether a line outside a frame is the whole answer, such as a refusal.
    fn one_line(&self, text: &str) -> bool {
        NOTHING_TO_SHOW
            .iter()
            .any(|answer| text.starts_with(answer))
            || replies::rejects(text)
    }

    // Whether this line opens the answer also without its opening boundary.
    fn opens(&self, _text: &str) -> bool {
        false
    }

    // Whether the answer ends with this line, before its closing boundary.
    fn last_line(&self, _text: &str) -> bool {
        false
    }

    // None when Hypixel did not answer. An answer that the wait cut short is not whole.
    fn answered(
        self: Box<Self>,
        core: &mut Core,
        answer: Option<Answer>,
        now: Instant,
    ) -> Vec<Action>;

    // Whether someone waits for the answer, such as a member who ran a query. Such a read that
    // did not go out fails after a long outage, as a guild command does. A read that only feeds
    // the bridge waits for the connection.
    fn asked(&self) -> bool {
        false
    }

    // Whether its line goes out again at once after a refusal for speed.
    fn goes_again(&self) -> bool {
        true
    }

    // Whether a command for officers asked, so its line goes ahead of waiting chat.
    fn by_officer(&self) -> bool {
        false
    }

    // Only a read that someone waits for fails.
    fn failed(self: Box<Self>, _core: &mut Core, _reason: &str, _now: Instant) -> Vec<Action> {
        Vec::new()
    }
}

#[derive(Default)]
pub(super) struct Answer {
    lines: Vec<String>,
    // The members with an online dot in a list.
    online: Vec<String>,
    // The answer ended, so no line of it is missing.
    whole: bool,
}

impl Answer {
    pub(super) fn lines(&self) -> Vec<&str> {
        self.lines.iter().map(String::as_str).collect()
    }

    pub(super) fn whole(&self) -> bool {
        self.whole
    }

    pub(super) fn online(&self) -> &[String] {
        &self.online
    }

    pub(super) fn list(&self) -> GuildList {
        GuildList::parse(&self.lines)
    }
}

// Hypixel's list of a guild's members by rank, which `/g members` and `/g online` show alike.
#[derive(Debug, Default)]
pub struct GuildList {
    pub name: Option<String>,
    // Each member as listed, with the Hypixel rank before the name.
    pub groups: Vec<(Rank, Vec<String>)>,
    // Members listed before any rank.
    pub unranked: Vec<String>,
    pub total: Option<u32>,
    pub online: Option<u32>,
}

impl GuildList {
    fn parse(lines: &[String]) -> Self {
        let mut list = Self::default();
        for line in lines {
            let Some(ChatLine::List(line)) = line_parser::parse(line) else {
                continue;
            };
            match line {
                ListLine::Name(name) => list.name = Some(name),
                ListLine::Rank(rank) => list.groups.push((rank, Vec::new())),
                ListLine::Members(members) => match list.groups.last_mut() {
                    Some((_, group)) => group.extend(members),
                    None => list.unranked.extend(members),
                },
                ListLine::Total(total) => list.total = Some(total),
                ListLine::Online(online) => list.online = Some(online),
                ListLine::End => {}
            }
        }
        list
    }

    // A line that no longer parses, or that the framing dropped, leaves fewer names than the
    // counts. The online count is checked only against a list with online dots.
    pub(super) fn adds_up(&self, online: &[String]) -> bool {
        let groups = self.groups.iter().map(|(_, names)| names.len());
        let listed = self.unranked.len() + groups.sum::<usize>();
        let total = self.total.is_some_and(|total| total as usize == listed);
        let shown = |count: u32| count as usize == online.len();
        total && (online.is_empty() || self.online.is_none_or(shown))
    }
}

// A read's answer as it comes in. Hypixel frames it with boundaries, which arrive one by one or
// in one packet.
#[derive(Default)]
pub(super) struct Framed {
    open: bool,
    done: bool,
    answer: Answer,
}

impl Framed {
    // Some(true) once the answer is done. The runner offers only a line that may answer, so
    // officer chat never shows in a public answer.
    pub(super) fn read(&mut self, read: &dyn GuildRead, line: &ClassifiedLine) -> Option<bool> {
        let mut lines: Vec<String> = line.text.lines().map(|text| text.trim().into()).collect();
        if let Some(start) = line
            .boundaries
            .first()
            .filter(|_| line.starts_at_boundary())
        {
            // A packet that opens the answer with lines in it holds the whole answer.
            if !lines.is_empty() {
                let end = line.boundaries.get(1);
                lines.truncate(end.map_or(usize::MAX, |end| end.after));
                self.answer.lines = start.title.iter().cloned().collect();
                self.add(read, line, lines, end.is_some());
                return Some(self.end());
            }
            if !self.open {
                self.open = true;
                self.answer.lines.extend(start.title.clone());
                return Some(false);
            }
            self.answer.whole = true;
            return Some(self.end());
        }
        if !self.open {
            let trimmed = line.text.trim();
            if read.one_line(trimmed) {
                self.answer.lines = vec![trimmed.to_string()];
                return Some(self.end());
            }
            if !lines.iter().any(|text| read.opens(text)) {
                return None;
            }
            self.open = true;
        }
        // Hypixel glued the closing divider to the last line.
        let ended = self.add(read, line, lines, !line.boundaries.is_empty());
        Some(ended && self.end())
    }

    // Whether the lines end the answer.
    fn add(
        &mut self,
        read: &dyn GuildRead,
        line: &ClassifiedLine,
        mut lines: Vec<String>,
        closed: bool,
    ) -> bool {
        // Only the dot's color shows whether a member is online.
        let online = line_parser::online_members(&line.text, &line.colors);
        self.answer.online.extend(online);
        let last = lines.iter().position(|text| read.last_line(text));
        if let Some(last) = last {
            lines.truncate(last + 1);
        }
        self.answer.lines.extend(lines);
        self.answer.whole = closed || last.is_some();
        self.answer.whole
    }

    fn end(&mut self) -> bool {
        self.done = true;
        true
    }

    // What came before the wait ran out also counts.
    pub(super) fn answer(self) -> Option<Answer> {
        (self.done || !self.answer.lines.is_empty()).then_some(self.answer)
    }
}
