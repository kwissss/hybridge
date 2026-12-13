use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;

use super::awaiting::{NO_ANSWER, Waiter};
use super::commands::{replies, result_embed};
use super::embeds::{GREEN, RED, YELLOW};
use super::panel::PanelInput;
use super::panel_pages::{Answer, Area, Control};
use super::panel_view::{Block, Style, button};
use super::{Action, Core, FormField, PanelResponse, in_game};

// Hypixel refuses a tenth line with "The Guild MOTD can only be 9 lines!".
const MAX_LINES: usize = 9;
// A longer line makes "g motd set 9 <line>" cross the limit of a command.
const MAX_LINE: usize = in_game::LINE_LIMIT - "g motd set 9 ".len();
const TITLE: &str = "Guild: Message Of The Day (Preview)";
const NO_MOTD: &str = "You do not have a MOTD!";

#[derive(Default)]
pub(super) struct Motd {
    // As Hypixel listed it last, or Hypixel's reply that listed no MOTD. None while it is read.
    lines: Option<Result<Vec<String>, String>>,
    reading: bool,
    // The lines that each panel's open form started from.
    forms: HashMap<NonZeroU64, Vec<String>>,
    // The state of each panel's latest save, under its page.
    notes: HashMap<NonZeroU64, String>,
    save: Option<Save>,
}

struct Save {
    panel: NonZeroU64,
    member: NonZeroU64,
    // The form's lines when it opened. The game must still show them, or the save stops.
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

    // A MOTD line can hold a colon, so the reply is read without the colon rule for chat.
    fn reply(&self, line: &str) -> Option<(String, bool)> {
        let parts = line
            .lines()
            .map(|part| part.trim().trim_end_matches('-'))
            .filter(|part| !part.is_empty());
        for part in parts {
            let done = match self {
                Step::Clear => part == "Cleared Guild MOTD",
                Step::Set(..) | Step::Add(..) => part.starts_with("Set line #"),
            };
            if done || (!part.contains(':') && replies::rejects(part)) {
                return Some((part.to_string(), done));
            }
        }
        None
    }

    fn apply(&self, lines: &mut Vec<String>) {
        match self {
            Step::Clear => lines.clear(),
            Step::Set(number, text) => lines[number - 1].clone_from(text),
            Step::Add(_, text) => lines.push(text.clone()),
        }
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

// Hypixel lists the MOTD as "| 1. text" under a framed title.
fn listed(output: &[&str]) -> Result<Vec<String>, String> {
    match output {
        [only] if *only == NO_MOTD => Ok(Vec::new()),
        [title, lines @ ..] if *title == TITLE => Ok(lines
            .iter()
            .filter_map(|line| {
                let (number, text) = line.strip_prefix("| ")?.split_once(". ")?;
                number
                    .bytes()
                    .all(|byte| byte.is_ascii_digit())
                    .then(|| text.to_string())
            })
            .collect()),
        _ => Err(output.join(" ")),
    }
}

fn numbered(lines: &[String]) -> String {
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

// Discord refuses an embed field over 1024 characters.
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
                blocks.push(Block::Text(numbered(lines)));
                blocks.push(Block::Buttons(vec![button(
                    panel,
                    Control::Page(Area::Motd, "edit".into()),
                    "Edit MOTD",
                    Style::Secondary,
                )]));
            }
        }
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
    ) -> Result<Vec<Action>, Answer> {
        let refuse = |text: &str| Err(Answer::Refusal(text.into()));
        match action {
            "edit" => {
                let Some(Ok(lines)) = &self.motd.lines else {
                    return refuse("Wait until the page shows the MOTD.");
                };
                self.motd.forms.insert(panel, lines.clone());
                Err(Answer::Form(PanelResponse::Form {
                    id: Control::Page(Area::Motd, "save".into()).id(panel),
                    title: "MOTD".into(),
                    fields: vec![FormField {
                        label: format!("One line each, at most {MAX_LINES} lines"),
                        value: lines.join("\n"),
                        long: true,
                        max_length: 4000,
                        required: false,
                    }],
                }))
            }
            "save" => {
                if !self.connections.minecraft() {
                    return refuse("The bridge is not connected to Hypixel.");
                }
                if self.motd.save.is_some() {
                    return refuse("Another MOTD change is saving. Try again when it is done.");
                }
                let Some(before) = self.motd.forms.remove(&panel) else {
                    return refuse("This form is out of date. Press Edit MOTD to open it again.");
                };
                let text = input.values.first().map(String::as_str).unwrap_or_default();
                let wanted: Vec<String> = text
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(|line| in_game::censor(line, &self.settings.filtered_words).0)
                    .collect();
                if wanted.len() > MAX_LINES {
                    return refuse(&format!(
                        "The MOTD can have at most {MAX_LINES} lines, and this one has {}.",
                        wanted.len()
                    ));
                }
                let long: Vec<String> = (1..=wanted.len())
                    .filter(|&number| wanted[number - 1].len() > MAX_LINE)
                    .map(|number| number.to_string())
                    .collect();
                if !long.is_empty() {
                    return refuse(&format!(
                        "These lines are too long after the filter: {}. A line can have at most {MAX_LINE} characters.",
                        long.join(", ")
                    ));
                }
                if wanted == before {
                    self.motd
                        .notes
                        .insert(panel, "-# The MOTD did not change.".into());
                    return Ok(vec![]);
                }
                self.motd.notes.insert(
                    panel,
                    "-# Checking the MOTD in the game before the save…".into(),
                );
                self.motd.save = Some(Save {
                    panel,
                    member: input.user,
                    before,
                    wanted,
                    steps: VecDeque::new(),
                    after: Vec::new(),
                });
                self.read_motd();
                Ok(vec![])
            }
            _ => Ok(vec![]),
        }
    }

    // A save waits for this read and stops when the game's MOTD is not the form's.
    pub(super) fn motd_listed(&mut self, output: Result<&[&str], &str>) -> Vec<Action> {
        self.motd.reading = false;
        let lines = match output {
            Ok(output) => listed(output),
            Err(reply) => Err(reply.to_string()),
        };
        self.motd.lines = Some(lines.clone());
        let mut actions = Vec::new();
        if let Some(save) = self.motd.save.as_mut()
            && save.steps.is_empty()
        {
            let stopped = match lines {
                Err(reply) => Some(format!(
                    "Hypixel did not list the MOTD, so nothing was saved. Hypixel said: {reply}"
                )),
                Ok(lines) if lines != save.before => Some(
                    "Someone changed the MOTD in the game after the form opened, so nothing was saved. The page shows the new MOTD."
                        .into(),
                ),
                Ok(lines) => {
                    save.steps = plan(&lines, &save.wanted);
                    save.after = lines;
                    None
                }
            };
            let panel = save.panel;
            match stopped {
                Some(note) => {
                    self.motd.save = None;
                    self.motd.notes.insert(panel, note);
                }
                None => {
                    self.motd.notes.insert(panel, "-# Saving the MOTD…".into());
                    self.next_motd_step();
                }
            }
        }
        actions.extend(self.redraw_panels(|area| area == Area::Motd));
        actions
    }

    fn next_motd_step(&mut self) {
        if let Some(step) = self.motd.save.as_ref().and_then(|save| save.steps.front()) {
            let line = step.line();
            self.send_queue.push(line.clone());
            self.awaiting.push(Waiter::Motd, &line);
        }
    }

    // Hypixel answers in order, so the line answers the save's oldest step.
    pub(super) fn motd_reply(&mut self, line: &str) -> Option<Vec<Action>> {
        if !self.awaiting.order().contains(&Waiter::Motd) {
            return None;
        }
        let save = self.motd.save.as_mut()?;
        let (reply, done) = save.steps.front()?.reply(line)?;
        self.awaiting.done(Waiter::Motd);
        if !done {
            return Some(self.motd_saved(Some(reply)));
        }
        let step = save.steps.pop_front().expect("the step answered");
        step.apply(&mut save.after);
        if save.steps.is_empty() {
            return Some(self.motd_saved(None));
        }
        self.next_motd_step();
        Some(vec![])
    }

    pub(super) fn motd_expired(&mut self) -> Vec<Action> {
        self.motd_saved(Some(NO_ANSWER.into()))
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
        self.motd.notes.insert(save.panel, note);
        let color = match refusal.as_deref() {
            None => GREEN,
            Some(NO_ANSWER) => YELLOW,
            Some(_) => RED,
        };
        let mut embed = result_embed("MOTD", "", color);
        embed.fields = vec![
            ("Member".into(), format!("<@{}>", save.member)),
            ("Before".into(), clipped(numbered(&save.before))),
            ("After".into(), clipped(numbered(&save.after))),
        ];
        embed
            .fields
            .extend(refusal.map(|reply| ("Reply".into(), reply)));
        let mut actions = vec![Action::audit(embed)];
        actions.extend(self.redraw_panels(|area| area == Area::Motd));
        actions
    }
}
