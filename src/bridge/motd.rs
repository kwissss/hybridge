use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::Instant;

use super::cards::{GREEN, RED, YELLOW};
use super::chat_line::{self, MotdReply};
use super::commands::{Level, replies};
use super::connection::NOT_CONNECTED;
use super::panel::PanelInput;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};
use super::runner::{NO_ANSWER, Outcome, Owner, Reader};
use super::{Action, Card, Core, FormField, MotdSchedule, PanelResponse, in_game};

// Hypixel refuses a tenth line with "The Guild MOTD can only be 9 lines!".
const MAX_LINES: usize = 9;
// A longer line makes "g motd set 9 <line>" cross the limit of a command.
const MAX_LINE: usize = in_game::LINE_LIMIT - "g motd set 9 ".len();

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |_, _| "### 📝 MOTD\nThe guild's message of the day".into(),
        button: "Edit",
    }),
    opened: |core, panel, _| {
        core.motd_opened(panel);
        Vec::new()
    },
    control: |core, click| core.motd_control(click.panel, click.action, click.input, click.now),
    closed: |core, panel| core.motd_closed(panel),
    ..Page::new(
        "motd",
        Level::Officer,
        Blocks::Own(|core, panel, _| core.motd_page(panel)),
    )
};

#[derive(Default)]
pub(super) struct Motd {
    // As Hypixel listed it last, or Hypixel's reply that listed no MOTD. None while it is read.
    pub(super) lines: Option<Result<Vec<String>, String>>,
    reading: bool,
    // The lines that each panel's open form started from.
    forms: HashMap<NonZeroU64, Vec<String>>,
    // The state of each panel's latest save, under its page.
    pub(super) notes: HashMap<NonZeroU64, String>,
    save: Option<Save>,
    pub(super) schedule: Option<MotdSchedule>,
    // The schedule that each panel shows for the officer to confirm.
    pub(super) drafts: HashMap<NonZeroU64, MotdSchedule>,
}

impl Motd {
    pub(super) fn new(schedule: Option<MotdSchedule>) -> Self {
        Self {
            schedule,
            ..Self::default()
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
    fn line(&self) -> String {
        match self {
            Step::Clear => "g motd clear".into(),
            Step::Set(number, text) => format!("g motd set {number} {text}"),
            Step::Add(_, text) => format!("g motd add {text}"),
        }
    }

    fn reader(&self) -> Reader {
        Reader::Motd(match self {
            Step::Clear => MotdReply::Cleared,
            Step::Set(..) | Step::Add(..) => MotdReply::LineSet,
        })
    }

    fn apply(&self, lines: &mut Vec<String>) {
        match self {
            Step::Clear => lines.clear(),
            Step::Set(number, text) => lines[number - 1].clone_from(text),
            Step::Add(_, text) => lines.push(text.clone()),
        }
    }
}

pub(super) fn read_reply(wanted: MotdReply, line: &str) -> Option<Outcome> {
    chat_line::motd_replies(line).find_map(|(part, reply)| {
        if reply == Some(wanted) {
            return Some(Outcome::Answered(part.into()));
        }
        (!part.contains(':') && replies::rejects(part)).then(|| Outcome::Failed(part.into()))
    })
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
    if lines.is_empty() {
        return "No MOTD".into();
    }
    let lines: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| format!("{}. {line}", index + 1))
        .collect();
    format!("```\n{}\n```", lines.join("\n"))
}

// The lines can fill most of a card's 4000 characters, and an audit entry holds the old and the new.
fn clipped(mut text: String) -> String {
    if text.len() > 1000 {
        text.truncate(text.floor_char_boundary(1000));
        text.push('…');
    }
    text
}

impl Core {
    pub(super) fn motd_opened(&mut self, panel: NonZeroU64) {
        self.motd.lines = None;
        self.motd.notes.remove(&panel);
        self.read_motd();
    }

    pub(super) fn motd_closed(&mut self, panel: NonZeroU64) {
        self.motd.forms.remove(&panel);
        self.motd.notes.remove(&panel);
        self.motd.drafts.remove(&panel);
    }

    fn read_motd(&mut self) {
        if !self.motd.reading && self.connections.minecraft() {
            self.motd.reading = true;
            self.query_motd();
        }
    }

    pub(super) fn motd_page(&self, panel: NonZeroU64) -> Vec<Block> {
        let mut blocks = vec![
            Block::Text("## 📝 MOTD\nThe guild's message of the day, as Hypixel lists it.".into()),
            Block::Divider { big: false },
        ];
        match &self.motd.lines {
            None if self.connections.minecraft() => {
                blocks.push(Block::Text("-# Reading the MOTD from Hypixel…".into()));
            }
            None => blocks.push(Block::Text(
                "-# The MOTD shows once the bridge is connected to Hypixel.".into(),
            )),
            Some(Err(reply)) => {
                blocks.push(Block::Text(format!(
                    "Hypixel did not list the MOTD: {reply}"
                )));
            }
            Some(Ok(lines)) => {
                let (text, label) = if lines.is_empty() {
                    ("The guild has no MOTD yet.".into(), "Set MOTD")
                } else {
                    (numbered(lines), "Edit MOTD")
                };
                blocks.push(Block::Text(text));
                blocks.push(Block::Buttons(vec![button(
                    panel,
                    Control::Page(Area::Motd, "edit".into()),
                    label,
                    Style::Secondary,
                )]));
            }
        }
        blocks.extend(self.schedule_blocks(panel));
        if let Some(note) = self.motd.notes.get(&panel) {
            blocks.push(Block::Text(note.clone()));
        }
        blocks
    }

    pub(super) fn motd_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        input: &PanelInput,
        now: Instant,
    ) -> Answer {
        let refuse = |text: &str| Answer::Refusal(text.into());
        match action {
            "edit" => {
                let Some(Ok(lines)) = &self.motd.lines else {
                    return refuse("Wait until the page shows the MOTD.");
                };
                self.motd.forms.insert(panel, lines.clone());
                Answer::Form(PanelResponse::Form {
                    id: Control::Page(Area::Motd, "save".into()).id(panel),
                    title: "MOTD".into(),
                    fields: vec![FormField {
                        label: format!("One line each, at most {MAX_LINES} lines"),
                        value: lines.join("\n"),
                        long: true,
                        max_length: 4000,
                        required: false,
                    }],
                })
            }
            "save" => {
                if !self.connections.minecraft() {
                    return refuse(NOT_CONNECTED);
                }
                if self.motd.save.is_some() {
                    return refuse("Another MOTD change is saving. Try again when it is done.");
                }
                let Some(before) = self.motd.forms.remove(&panel) else {
                    return refuse("This form is out of date. Press Edit MOTD to open it again.");
                };
                let text = input.values.first().map(String::as_str).unwrap_or_default();
                let wanted = match self.form_lines(text) {
                    Ok(wanted) => wanted,
                    Err(text) => return Answer::Refusal(text),
                };
                if wanted == before {
                    self.motd
                        .notes
                        .insert(panel, "-# The MOTD did not change.".into());
                    return Answer::Redraw(vec![]);
                }
                self.motd.notes.insert(
                    panel,
                    "-# Checking the MOTD in the game before the save…".into(),
                );
                self.write_motd(Purpose::Form(panel), input.user, Some(before), wanted);
                Answer::Redraw(vec![])
            }
            _ => self.schedule_control(panel, action, input, now),
        }
    }

    // The MOTD lines of a form's text, after the filter, or why the game would not take them.
    pub(super) fn form_lines(&self, text: &str) -> Result<Vec<String>, String> {
        let lines: Vec<String> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| in_game::censor(line, self.settings.filtered_words()).0)
            .collect();
        if lines.len() > MAX_LINES {
            return Err(format!(
                "The MOTD can have at most {MAX_LINES} lines, and this one has {}.",
                lines.len()
            ));
        }
        let long: Vec<String> = (1..=lines.len())
            .filter(|&number| lines[number - 1].len() > MAX_LINE)
            .map(|number| number.to_string())
            .collect();
        if !long.is_empty() {
            return Err(format!(
                "These lines are too long after the filter: {}. A line can have at most {MAX_LINE} characters. Some letters and symbols, such as é, count as more than one.",
                long.join(", ")
            ));
        }
        Ok(lines)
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
            Ok(output) => chat_line::motd_lines(output),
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
                            "Hypixel did not list the MOTD, so nothing was saved. Hypixel said: {reply}"
                        ),
                        Ok(()) => "Someone changed the MOTD in the game after the form opened, so nothing was saved. The page shows the new MOTD.".into(),
                    };
                    self.motd.notes.insert(panel, note);
                }
                (Some(stopped), _) => {
                    self.motd.save = None;
                    actions.extend(self.schedule_stopped(purpose, stopped));
                }
                // The schedule can ask for the MOTD that the game already shows.
                (None, _) if nothing_to_do => return self.motd_saved(None),
                (None, Purpose::Form(panel)) => {
                    self.motd.notes.insert(panel, "-# Saving the MOTD…".into());
                    self.next_motd_step();
                }
                (None, _) => self.next_motd_step(),
            }
        }
        actions.extend(self.redraw_panels(|area| area == Area::Motd));
        actions
    }

    fn next_motd_step(&mut self) {
        if let Some(step) = self.motd.save.as_ref().and_then(|save| save.steps.front()) {
            let (line, reader) = (step.line(), step.reader());
            self.run_in_game(line, reader, Owner::MotdStep);
        }
    }

    // Hypixel answers in order, so the outcome is the save's oldest step's.
    pub(super) fn motd_step_answered(&mut self, outcome: Outcome) -> Vec<Action> {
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
    fn motd_saved(&mut self, refusal: Option<String>) -> Vec<Action> {
        let Some(save) = self.motd.save.take() else {
            return vec![];
        };
        self.motd.lines = Some(Ok(save.after.clone()));
        let note = match &refusal {
            None => "✅ Saved the MOTD.".into(),
            Some(reply) => {
                let lost: Vec<String> = save
                    .steps
                    .iter()
                    .filter_map(|step| match step {
                        Step::Clear => None,
                        Step::Set(number, text) | Step::Add(number, text) => {
                            Some(format!("- Line {number}: {text}"))
                        }
                    })
                    .collect();
                format!(
                    "⚠️ These lines did not save. Hypixel said: {reply}\n{}",
                    lost.join("\n")
                )
            }
        };
        let color = match refusal.as_deref() {
            None => GREEN,
            Some(NO_ANSWER) => YELLOW,
            Some(_) => RED,
        };
        let mut text = String::new();
        let mut actions = match save.purpose {
            Purpose::Form(panel) => {
                self.motd.notes.insert(panel, note);
                vec![]
            }
            purpose => {
                let (written, actions) = self.schedule_written(purpose, &save.before, &save.after);
                text = written;
                actions
            }
        };
        let mut facts = vec![
            ("Member".into(), format!("<@{}>", save.member)),
            ("Before".into(), clipped(numbered(&save.before))),
            ("After".into(), clipped(numbered(&save.after))),
        ];
        facts.extend(refusal.map(|reply| ("Reply".into(), reply)));
        actions.push(Action::audit(
            Card::titled("MOTD", &text, color).with_facts(facts),
        ));
        actions.extend(self.redraw_panels(|area| area == Area::Motd));
        actions
    }
}
