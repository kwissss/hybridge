use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::Press;
use super::calendar::{days_in_month, midnight};
use super::cards::{YELLOW, unix};
use super::disabled::Feature;
use super::game_permissions::GamePermission;
use super::motd::{Purpose, numbered};
use super::motd_page::MotdView;
use super::panel_pages::{Answer, Area, Control};
use super::panel_view::{Block, Style, button};
use super::{Action, Card, Core, FormField, PanelButton, PanelResponse, Part};

// A MOTD that the bridge writes at the start and takes back at the end.
#[derive(Debug, Clone, PartialEq)]
pub struct MotdSchedule {
    pub lines: Vec<String>,
    pub start: SystemTime,
    // None for a schedule without an end.
    pub end: Option<SystemTime>,
    pub officer: NonZeroU64,
    // The MOTD from before, once the start wrote the lines. The lines are then what the game
    // took.
    pub previous: Option<Vec<String>>,
}

const EXAMPLE: &str = "2026-12-24 18:00";

// The form's time in UTC, such as 2026-12-24 18:00.
fn utc(text: &str) -> Option<SystemTime> {
    let (date, time) = text.trim().split_once(' ')?;
    let [year, month, day] = numbers(date, '-')?;
    let [hour, minute] = numbers(time, ':')?;
    let valid = year >= 1970
        && (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day)
        && hour < 24
        && minute < 60;
    if !valid {
        return None;
    }
    Some(midnight(year, month, day) + Duration::from_secs(hour * 3600 + minute * 60))
}

fn numbers<const N: usize>(text: &str, separator: char) -> Option<[u64; N]> {
    let numbers: Option<Vec<u64>> = text
        .split(separator)
        .map(|part| {
            let digits = !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
            digits.then(|| part.parse().ok()).flatten()
        })
        .collect();
    numbers?.try_into().ok()
}

fn times(schedule: &MotdSchedule) -> String {
    let start = unix(schedule.start);
    let start = match schedule.previous {
        Some(_) => format!("Started <t:{start}:f>"),
        None => format!("Starts <t:{start}:f>"),
    };
    let end = match schedule.end {
        Some(end) => format!("Ends <t:{}:f>", unix(end)),
        None => "No end".into(),
    };
    format!("{start}\n{end}")
}

fn form_field(label: &str, value: String, long: bool, required: bool) -> FormField {
    FormField {
        label: label.into(),
        value,
        long,
        max_length: if long { 4000 } else { 16 },
        required,
    }
}

impl Core {
    pub(super) fn schedule_blocks(&self, panel: NonZeroU64) -> Vec<Block> {
        let control = |action: &str| Control::Page(Area::Motd, action.into());
        let draft = self
            .panels
            .view::<MotdView>(panel)
            .and_then(|view| view.draft.as_ref());
        let (text, schedule, buttons) = if let Some(draft) = draft {
            let text = "Check the times. Discord shows them in your time zone.";
            let buttons = vec![
                button(
                    panel,
                    control("confirm"),
                    "Confirm schedule",
                    Style::Success,
                ),
                button(panel, control("discard"), "Discard", Style::Secondary),
            ];
            (text.to_string(), draft, buttons)
        } else if let Some(schedule) = &self.motd.schedule {
            let text = format!("Set by <@{}>.", schedule.officer);
            let cancel = button(panel, control("cancel"), "Cancel schedule", Style::Danger);
            (text, schedule, vec![cancel])
        } else {
            return vec![Block::Section {
                text: "**Schedule MOTD**\nShows a MOTD for a set time, then puts the old one back."
                    .into(),
                button: PanelButton {
                    disabled: !self.can_run(Feature::MotdChanges),
                    ..button(panel, control("schedule"), "Schedule", Style::Secondary)
                },
            }];
        };
        vec![
            Block::Divider { big: false },
            Block::Text(format!("### Scheduled MOTD\n{text}\n{}", times(schedule))),
            Block::Text(numbered(&schedule.lines)),
            Block::Buttons(buttons),
        ]
    }

    pub(super) fn schedule_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        press: &Press,
        now: Instant,
    ) -> Answer {
        const ONE: &str = "One schedule at a time. Cancel the scheduled MOTD first.";
        match action {
            "schedule" if self.motd.schedule.is_some() => Answer::Refusal(ONE.into()),
            "schedule" => {
                let lines = match &self.motd.lines {
                    Some(Ok(lines)) => lines.join("\n"),
                    _ => String::new(),
                };
                Answer::Form(PanelResponse::Form {
                    id: Control::Page(Area::Motd, "preview".into()).id(panel),
                    title: "Schedule MOTD".into(),
                    fields: vec![
                        form_field("One line each, at most 9 lines", lines, true, true),
                        form_field(
                            &format!("Start in UTC, such as {EXAMPLE}"),
                            String::new(),
                            false,
                            true,
                        ),
                        form_field("End in UTC, empty for no end", String::new(), false, false),
                    ],
                })
            }
            "preview" => match self.schedule_draft(press, now) {
                Ok(draft) => {
                    self.motd_note(panel, None);
                    if let Some(view) = self.panels.view_mut::<MotdView>(panel) {
                        view.draft = Some(draft);
                    }
                    Answer::Redraw(vec![])
                }
                Err(text) => Answer::Refusal(text),
            },
            "confirm" if self.motd.schedule.is_some() => Answer::Refusal(ONE.into()),
            "confirm" => {
                let view = self.panels.view_mut::<MotdView>(panel);
                let Some(draft) = view.and_then(|view| view.draft.take()) else {
                    return Answer::Redraw(vec![]);
                };
                self.motd.schedule = Some(draft.clone());
                self.motd.told_waiting = false;
                Answer::Redraw(vec![Action::Save(Part::MotdSchedule(Some(draft)))])
            }
            "discard" => {
                if let Some(view) = self.panels.view_mut::<MotdView>(panel) {
                    view.draft = None;
                }
                Answer::Redraw(vec![])
            }
            "cancel" if self.motd.schedule.take().is_some() => {
                let note = "-# Cancelled the schedule. The MOTD in the game stays as it is.";
                self.motd_note(panel, Some(note.into()));
                Answer::Redraw(vec![Action::Save(Part::MotdSchedule(None))])
            }
            _ => Answer::Redraw(vec![]),
        }
    }

    fn schedule_draft(&self, press: &Press, now: Instant) -> Result<MotdSchedule, String> {
        let value = |index: usize| press.values.get(index).map_or("", |text| text.trim());
        let lines = self.form_lines(value(0))?;
        let time = |which: &str, text: &str| {
            utc(text).ok_or_else(|| {
                format!(
                    "Write the {which} in UTC as year-month-day hour:minute, for example {EXAMPLE}."
                )
            })
        };
        let start = time("start", value(1))?;
        let end = match value(2) {
            "" => None,
            text => Some(time("end", text)?),
        };
        if end.is_some_and(|end| end <= start) {
            return Err(format!(
                "The end must come after the start, for example start {EXAMPLE} and end 2026-12-24 22:00."
            ));
        }
        if end.is_some_and(|end| end <= self.wall_time(now)) {
            return Err("The end has passed, so this schedule would never start.".into());
        }
        Ok(MotdSchedule {
            lines,
            start,
            end,
            officer: press.user,
            previous: None,
        })
    }

    pub(super) fn motd_schedule_tick(&mut self, now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let Some(schedule) = &self.motd.schedule else {
            return vec![];
        };
        let ended = schedule.end.filter(|&end| wall >= end);
        let permitted = self.can_run(Feature::MotdChanges);
        let without = || {
            format!(
                "the bridge account's rank doesn't have the {} permission",
                GamePermission::ModifyMotd.name()
            )
        };
        if let (None, Some(end)) = (&schedule.previous, ended) {
            let why = if permitted {
                "the bridge was offline the whole time".into()
            } else {
                without()
            };
            let text = format!(
                "The scheduled MOTD from <t:{}:f> to <t:{}:f> didn't start, because {why}.",
                unix(schedule.start),
                unix(end)
            );
            return self.schedule_over(&text);
        }
        let due = schedule.previous.is_none() && wall >= schedule.start;
        if due && !permitted && !self.motd.told_waiting {
            self.motd.told_waiting = true;
            let text = format!(
                "The scheduled MOTD didn't start at <t:{}:f>, because {}. It starts once the rank has it.",
                unix(schedule.start),
                without()
            );
            return self.tell_officers(&text);
        }
        if self.motd_saving() || !self.connections.minecraft() || !permitted {
            return vec![];
        }
        let (purpose, expected, wanted) = match &schedule.previous {
            None if wall >= schedule.start => (Purpose::Start, None, schedule.lines.clone()),
            Some(previous) if ended.is_some() => {
                (Purpose::End, Some(schedule.lines.clone()), previous.clone())
            }
            _ => return vec![],
        };
        self.write_motd(purpose, schedule.officer, expected, wanted);
        vec![]
    }

    // The save for the schedule stopped before its steps, after Hypixel's reply to the list,
    // or because the game showed another MOTD.
    pub(super) fn schedule_stopped(
        &mut self,
        purpose: Purpose,
        stopped: Result<(), String>,
    ) -> Vec<Action> {
        let text = match (purpose, stopped) {
            (Purpose::End, Ok(())) => "The scheduled MOTD ended, but someone changed the MOTD in the game meanwhile, so the bridge left it.".into(),
            (Purpose::End, Err(reply)) => format!(
                "The scheduled MOTD ended, but Hypixel didn't list the MOTD, so the old one isn't back. Hypixel said: {reply}"
            ),
            (_, Ok(())) => "The scheduled MOTD didn't start.".into(),
            (_, Err(reply)) => format!(
                "The scheduled MOTD didn't start, because Hypixel didn't list the MOTD. Hypixel said: {reply}"
            ),
        };
        self.schedule_over(&text)
    }

    // The schedule's save is done. The text is for its audit entry.
    pub(super) fn schedule_written(
        &mut self,
        purpose: Purpose,
        before: &[String],
        after: &[String],
    ) -> (String, Vec<Action>) {
        let Some(schedule) = self.motd.schedule.as_mut() else {
            return (String::new(), vec![]);
        };
        if purpose == Purpose::Start && schedule.end.is_some() {
            schedule.previous = Some(before.to_vec());
            schedule.lines = after.to_vec();
            let saved = Action::Save(Part::MotdSchedule(Some(schedule.clone())));
            return ("The scheduled MOTD started.".into(), vec![saved]);
        }
        self.motd.schedule = None;
        let text = match purpose {
            Purpose::Start => "The scheduled MOTD started, and it stays.",
            _ => "The scheduled MOTD ended, and the old MOTD is back.",
        };
        (text.into(), vec![Action::Save(Part::MotdSchedule(None))])
    }

    fn schedule_over(&mut self, text: &str) -> Vec<Action> {
        self.motd.schedule = None;
        let mut actions = vec![Action::Save(Part::MotdSchedule(None))];
        actions.extend(self.tell_officers(text));
        actions
    }

    // Officers hear it where they talk, or else where alerts go.
    fn tell_officers(&mut self, text: &str) -> Vec<Action> {
        match self.access().officer_or_log_channel() {
            Some(channel) => self.post_card(channel, Card::titled("MOTD", text, YELLOW)),
            None => vec![],
        }
    }
}
