use std::collections::VecDeque;
use std::num::NonZeroU64;
use std::time::Instant;

use super::cards::{RED, YELLOW};
use super::chat_line::ClassifiedLine;
use super::commands::replies;
use super::discord_text::OutsideText;
use super::game_permissions::GamePermission;
use super::guild_commands::{GuildCommand, NO_ANSWER, Outcome, ReplyLine};
use super::guild_reads::{Answer, GuildRead};
use super::head_places::in_code;
use super::in_game::{GameLine, TooLong};
use super::line_parser::{self, MotdReply};
use super::log_entry::LogEntry;
use super::{Action, Core, Mark, MotdSchedule};

// Hypixel refuses a tenth line with "The Guild MOTD can only be 9 lines!".
pub(super) const MAX_LINES: usize = 9;
// The step that leaves a MOTD line the least room.
const LONGEST_STEP: &str = "g motd set 9";
const MAX_LINE: usize = GameLine::room(LONGEST_STEP);
// Hypixel shows the bridge account the MOTD under this title when it logs in.
const LOGIN_TITLE: &str = "Guild: Message Of The Day";
// The characters of a MOTD in an entry. A card holds 4,000, and the longest MOTD has over 2,000.
const IN_ENTRY: usize = 1500;

#[derive(Default)]
pub(super) struct Motd {
    // As Hypixel listed it last, or Hypixel's reply that listed no MOTD. None while it is read.
    pub(super) lines: Option<Result<Vec<String>, String>>,
    reading: bool,
    save: Option<Save>,
    pub(super) schedule: Option<MotdSchedule>,
    // Officers heard that the schedule's start waits for the permission.
    pub(super) told_waiting: bool,
    // The number of lines of the MOTD that Hypixel shows at login, while more can come.
    at_login: Option<usize>,
}

impl Motd {
    pub(super) fn new(schedule: Option<MotdSchedule>) -> Self {
        Self {
            schedule,
            ..Self::default()
        }
    }

    // Whether the line belongs to the MOTD that Hypixel shows at login, which nothing reads. A
    // guild command in flight would take its boundaries for its own answer's.
    pub(super) fn login_line(&mut self, line: &ClassifiedLine) -> bool {
        let opens = line.starts_at_boundary()
            && line
                .boundaries
                .first()
                .and_then(|start| start.title.as_deref())
                == Some(LOGIN_TITLE);
        let Some(came) = (if opens { Some(0) } else { self.at_login }) else {
            return false;
        };
        let came = came + line.text.lines().count();
        // The MOTD ends at its next boundary. It has at most 9 lines, so a lost boundary does
        // not keep it open.
        let ends = line.boundaries.len() > usize::from(opens) || came > MAX_LINES;
        self.at_login = (!ends).then_some(came);
        true
    }
}

// The read of the MOTD as Hypixel lists it.
struct MotdRead;

impl GuildRead for MotdRead {
    fn line(&self) -> GameLine {
        GameLine::fixed("g motd list")
    }

    fn kind(&self) -> &'static str {
        "g motd"
    }

    fn answered(
        self: Box<Self>,
        core: &mut Core,
        answer: Option<Answer>,
        _: Instant,
    ) -> Vec<Action> {
        match answer {
            Some(answer) => core.motd_listed(Ok(&answer.lines())),
            None => core.motd_listed(Err(NO_ANSWER)),
        }
    }
}

// What a save is for: a panel's form, or the start or end of the schedule.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Purpose {
    Form(NonZeroU64),
    Start,
    End,
}

struct Save {
    purpose: Purpose,
    member: NonZeroU64,
    // The game must still show this MOTD, or the save stops. None takes any MOTD.
    expected: Option<Vec<String>>,
    // The MOTD as the game listed it before the steps.
    before: Vec<String>,
    wanted: Vec<String>,
    // Filled once the game's MOTD matches the form's.
    steps: VecDeque<Step>,
    // The MOTD after the steps that Hypixel accepted.
    after: Vec<String>,
}

// The line numbers count from 1, as Hypixel counts them.
enum Step {
    Clear,
    Set(usize, String),
    Add(usize, String),
}

impl Step {
    // The filter already took the form's lines, and the end of the schedule writes the old MOTD
    // as the game had it. Such an old line can be too long, and the save still writes the rest.
    fn line(&self) -> GameLine {
        let written = |start: &str, text: &str| {
            GameLine::free_text(start, text, 0, &[]).unwrap_or_else(TooLong::cut)
        };
        match self {
            Step::Clear => GameLine::fixed("g motd clear"),
            Step::Set(number, text) => written(&format!("g motd set {number}"), text),
            Step::Add(_, text) => written("g motd add", text),
        }
    }

    fn in_game(&self) -> MotdStep {
        let reply = match self {
            Step::Clear => MotdReply::Cleared,
            Step::Set(..) | Step::Add(..) => MotdReply::LineSet,
        };
        MotdStep { reply }
    }

    fn apply(&self, lines: &mut Vec<String>) {
        match self {
            Step::Clear => lines.clear(),
            Step::Set(number, text) => lines[number - 1].clone_from(text),
            Step::Add(_, text) => lines.push(text.clone()),
        }
    }
}

// The oldest step of the MOTD save, whose outcome the save takes.
struct MotdStep {
    reply: MotdReply,
}

impl GuildCommand for MotdStep {
    fn kind(&self) -> &'static str {
        "g motd"
    }

    // A MOTD line can hold a colon, so the reply is read without the colon rule for chat.
    fn read(&self, line: &ReplyLine) -> Option<Outcome> {
        line_parser::motd_replies(line.line).find_map(|(part, reply)| {
            if reply == Some(self.reply) {
                return Some(Outcome::Answered(part.into()));
            }
            if part.contains(':') || !replies::rejects(part) {
                None
            } else if replies::lacks_permission(part) {
                Some(Outcome::Forbidden(part.into()))
            } else {
                Some(Outcome::Failed(part.into()))
            }
        })
    }

    fn permission(&self) -> Option<GamePermission> {
        Some(GamePermission::ModifyMotd)
    }

    fn changes_guild(&self) -> bool {
        true
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, _: Instant) -> Vec<Action> {
        core.motd_step_answered(outcome)
    }
}

// Hypixel has no command that removes or moves one line, so such a change writes every line.
fn plan(old: &[String], new: &[String]) -> VecDeque<Step> {
    let moved = old
        .iter()
        .enumerate()
        .any(|(index, line)| new.get(index) != Some(line) && new.contains(line));
    if new.len() < old.len() || moved {
        let adds = new
            .iter()
            .enumerate()
            .map(|(index, line)| Step::Add(index + 1, line.clone()));
        return std::iter::once(Step::Clear).chain(adds).collect();
    }
    new.iter()
        .enumerate()
        .filter(|&(index, line)| old.get(index) != Some(line))
        .map(|(index, line)| {
            if index < old.len() {
                Step::Set(index + 1, line.clone())
            } else {
                Step::Add(index + 1, line.clone())
            }
        })
        .collect()
}

pub(super) fn numbered(lines: &[String]) -> String {
    numbered_within(lines, usize::MAX)
}

// The shortened text ends inside its code block.
fn numbered_within(lines: &[String], most: usize) -> String {
    if lines.is_empty() {
        return "No MOTD".into();
    }
    let lines: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| format!("{}. {line}", index + 1))
        .collect();
    // Three backticks in a line would end the code block.
    let mut text = in_code(&lines.join("\n")).replace('`', "`\u{200b}");
    if let Some((end, _)) = text.char_indices().nth(most) {
        text.truncate(end);
        text.push('…');
    }
    format!("```\n{text}\n```")
}

impl Core {
    pub(super) fn read_motd(&mut self) {
        if !self.motd.reading && self.connections.minecraft() {
            self.motd.reading = true;
            self.read_in_game(MotdRead);
        }
    }

    // The MOTD lines of a form's text, after the filter, or why the game would not take them.
    pub(super) fn form_lines(&self, text: &str) -> Result<Vec<String>, String> {
        let lines: Vec<Result<GameLine, TooLong>> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| GameLine::free_text(LONGEST_STEP, line, 0, self.settings.filtered_words()))
            .collect();
        if lines.len() > MAX_LINES {
            return Err(format!(
                "The MOTD can have at most {MAX_LINES} lines. This one has {}.",
                lines.len()
            ));
        }
        let long: Vec<String> = (1..=lines.len())
            .filter(|&number| lines[number - 1].is_err())
            .map(|number| number.to_string())
            .collect();
        if !long.is_empty() {
            return Err(format!(
                "These lines are too long after the filter: {}. A line fits {MAX_LINE} characters, and letters such as é count as more than one.",
                long.join(", ")
            ));
        }
        Ok(lines
            .into_iter()
            .flatten()
            .map(|line| line.text_after(LONGEST_STEP).to_string())
            .collect())
    }

    pub(super) fn motd_saving(&self) -> bool {
        self.motd.save.is_some()
    }

    pub(super) fn write_motd(
        &mut self,
        purpose: Purpose,
        member: NonZeroU64,
        expected: Option<Vec<String>>,
        wanted: Vec<String>,
    ) {
        self.motd.save = Some(Save {
            purpose,
            member,
            expected,
            before: Vec::new(),
            wanted,
            steps: VecDeque::new(),
            after: Vec::new(),
        });
        self.read_motd();
    }

    // A save waits for this read and stops when the game's MOTD is not the form's.
    pub(super) fn motd_listed(&mut self, output: Result<&[&str], &str>) -> Vec<Action> {
        self.motd.reading = false;
        let lines = match output {
            Ok(output) => line_parser::motd_lines(output),
            Err(reply) => Err(reply.to_string()),
        };
        self.motd.lines = Some(lines.clone());
        let mut actions = Vec::new();
        if let Some(save) = self.motd.save.as_mut()
            && save.steps.is_empty()
        {
            let stopped = match lines {
                Err(reply) => Some(Err(reply)),
                Ok(lines)
                    if save
                        .expected
                        .as_ref()
                        .is_some_and(|expected| *expected != lines) =>
                {
                    Some(Ok(()))
                }
                Ok(lines) => {
                    save.steps = plan(&lines, &save.wanted);
                    save.before.clone_from(&lines);
                    save.after = lines;
                    None
                }
            };
            let (purpose, nothing_to_do) = (save.purpose, save.steps.is_empty());
            match (stopped, purpose) {
                (Some(stopped), Purpose::Form(panel)) => {
                    self.motd.save = None;
                    let note = match stopped {
                        Err(reply) => format!(
                            "Hypixel didn't list the MOTD, so nothing was saved. Hypixel said: {reply}"
                        ),
                        Ok(()) => "Someone changed the MOTD in the game meanwhile, so nothing was saved. The page shows the new MOTD.".into(),
                    };
                    self.motd_note(panel, Some(note));
                }
                (Some(stopped), _) => {
                    self.motd.save = None;
                    actions.extend(self.schedule_stopped(purpose, stopped));
                }
                // The schedule can ask for the MOTD that the game already shows.
                (None, _) if nothing_to_do => return self.motd_saved(None),
                (None, Purpose::Form(panel)) => {
                    self.motd_note(panel, Some("-# Saving the MOTD…".into()));
                    self.next_motd_step();
                }
                (None, _) => self.next_motd_step(),
            }
        }
        actions
    }

    fn next_motd_step(&mut self) {
        if let Some(step) = self.motd.save.as_ref().and_then(|save| save.steps.front()) {
            self.run_in_game(step.line(), step.in_game());
        }
    }

    // Hypixel answers in order, so the outcome is the save's oldest step's.
    fn motd_step_answered(&mut self, outcome: Outcome) -> Vec<Action> {
        // The schedule waits for the permission, as it does when a read of the permissions lacks
        // it.
        if matches!(outcome, Outcome::Forbidden(_))
            && self
                .motd
                .save
                .take_if(|save| !matches!(save.purpose, Purpose::Form(_)))
                .is_some()
        {
            return vec![];
        }
        if !matches!(outcome, Outcome::Answered(_)) {
            return self.motd_saved(Some(outcome.reply().0));
        }
        let Some(save) = self.motd.save.as_mut() else {
            return vec![];
        };
        let step = save.steps.pop_front().expect("the step answered");
        step.apply(&mut save.after);
        if save.steps.is_empty() {
            return self.motd_saved(None);
        }
        self.next_motd_step();
        vec![]
    }

    // The steps left did not run, so their lines did not save.
    fn motd_saved(&mut self, refusal: Option<OutsideText>) -> Vec<Action> {
        let Some(save) = self.motd.save.take() else {
            return vec![];
        };
        self.motd.lines = Some(Ok(save.after.clone()));
        let note = match &refusal {
            None => format!("{} Saved the MOTD.", self.mark(Mark::Success)),
            Some(reply) => {
                let lost: Vec<String> = save
                    .steps
                    .iter()
                    .filter_map(|step| match step {
                        Step::Clear => None,
                        Step::Set(number, text) | Step::Add(number, text) => {
                            Some(format!("- Line {number}: {}", OutsideText::from(text)))
                        }
                    })
                    .collect();
                format!(
                    "{} These lines didn't save. Hypixel said: {reply}\n{}",
                    self.mark(Mark::Warning),
                    lost.join("\n")
                )
            }
        };
        let entry = match refusal {
            None => LogEntry::new(Mark::PageMotd, "MOTD changed", YELLOW),
            Some(_) => LogEntry::new(Mark::Error, "MOTD not saved", RED),
        };
        let member = format!("<@{}>", save.member);
        let (by, schedule, mut actions) = match save.purpose {
            Purpose::Form(panel) => {
                self.motd_note(panel, Some(note));
                (member, "", vec![])
            }
            purpose => {
                let complete = refusal.is_none();
                let (schedule, actions) =
                    self.schedule_written(purpose, &save.before, &save.after, complete);
                let by = format!("MOTD schedule, set by {member}");
                (by, schedule, actions)
            }
        };
        actions.push(Action::audit(
            entry
                .fact("Before", numbered_within(&save.before, IN_ENTRY))
                .fact("After", numbered_within(&save.after, IN_ENTRY))
                .fact("By", by)
                .fact("Schedule", schedule)
                .fact_if("Reason", refusal),
        ));
        actions
    }
}
