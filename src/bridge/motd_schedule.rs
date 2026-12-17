use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::commands::result_embed;
use super::embeds::{YELLOW, unix};
use super::motd::{Purpose, numbered};
use super::panel::PanelInput;
use super::panel_pages::{Answer, Area, Control};
use super::panel_view::{Block, Style, button};
use super::{Action, Core, FormField, PanelResponse};

// A MOTD that the bridge writes at the start and takes back at the end.
#[derive(Debug, Clone, PartialEq)]
pub struct MotdSchedule {
    pub lines: Vec<String>,
    pub start: SystemTime,
    // None for a schedule without an end.
    pub end: Option<SystemTime>,
    // The officer who set the schedule.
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
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    let valid = year >= 1970
        && (1..=12).contains(&month)
        && (1..=days_in_month).contains(&day)
        && hour < 24
        && minute < 60;
    if !valid {
        return None;
    }
    // Days from 1970-01-01 to the date, counted in years that start in March, so that the
    // leap day comes last.
    let year = if month <= 2 { year - 1 } else { year };
    let (era, year_of_era) = (year / 400, year % 400);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(UNIX_EPOCH + Duration::from_secs(days * 86_400 + hour * 3600 + minute * 60))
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
        let (text, schedule, buttons) = if let Some(draft) = self.motd.drafts.get(&panel) {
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
            let schedule = button(
                panel,
                control("schedule"),
                "Schedule MOTD",
                Style::Secondary,
            );
            return vec![Block::Buttons(vec![schedule])];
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
        input: &PanelInput,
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
            "preview" => match self.schedule_draft(input, now) {
                Ok(draft) => {
                    self.motd.notes.remove(&panel);
                    self.motd.drafts.insert(panel, draft);
                    Answer::Redraw(vec![])
                }
                Err(text) => Answer::Refusal(text),
            },
            "confirm" if self.motd.schedule.is_some() => Answer::Refusal(ONE.into()),
            "confirm" => {
                let Some(draft) = self.motd.drafts.remove(&panel) else {
                    return Answer::Redraw(vec![]);
                };
                self.motd.schedule = Some(draft.clone());
                Answer::Redraw(vec![Action::SaveMotdSchedule(Some(draft))])
            }
            "discard" => {
                self.motd.drafts.remove(&panel);
                Answer::Redraw(vec![])
            }
            "cancel" if self.motd.schedule.take().is_some() => {
                let note = "-# Cancelled the schedule. The MOTD in the game stays as it is.";
                self.motd.notes.insert(panel, note.into());
                Answer::Redraw(vec![Action::SaveMotdSchedule(None)])
            }
            _ => Answer::Redraw(vec![]),
        }
    }

    fn schedule_draft(&self, input: &PanelInput, now: Instant) -> Result<MotdSchedule, String> {
        let value = |index: usize| input.values.get(index).map_or("", |text| text.trim());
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
            officer: input.user,
            previous: None,
        })
    }

    pub(super) fn motd_schedule_tick(&mut self, now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let Some(schedule) = &self.motd.schedule else {
            return vec![];
        };
        let ended = schedule.end.filter(|&end| wall >= end);
        if let (None, Some(end)) = (&schedule.previous, ended) {
            let text = format!(
                "The scheduled MOTD from <t:{}:f> to <t:{}:f> did not start, because the bridge was not connected to Hypixel between its start and its end.",
                unix(schedule.start),
                unix(end)
            );
            return self.schedule_over(&text);
        }
        if self.motd_saving() || !self.connections.minecraft() {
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
            (Purpose::End, Ok(())) => "The scheduled MOTD ended, but someone changed the MOTD in the game during the schedule. The bridge left it as it is.".into(),
            (Purpose::End, Err(reply)) => format!(
                "The scheduled MOTD ended, but Hypixel did not list the MOTD, so the MOTD from before is not back. Hypixel said: {reply}"
            ),
            (_, Ok(())) => "The scheduled MOTD did not start.".into(),
            (_, Err(reply)) => format!(
                "The scheduled MOTD did not start, because Hypixel did not list the MOTD. Hypixel said: {reply}"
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
            let saved = Action::SaveMotdSchedule(Some(schedule.clone()));
            return ("The scheduled MOTD started.".into(), vec![saved]);
        }
        self.motd.schedule = None;
        let text = match purpose {
            Purpose::Start => "The scheduled MOTD started. It has no end.",
            _ => "The scheduled MOTD ended, and the MOTD from before is back.",
        };
        (text.into(), vec![Action::SaveMotdSchedule(None)])
    }

    // Officers hear it where they talk, or else where alerts go.
    fn schedule_over(&mut self, text: &str) -> Vec<Action> {
        self.motd.schedule = None;
        let mut actions = vec![Action::SaveMotdSchedule(None)];
        let channel = self.settings.officer_channel.or(self.settings.log_channel);
        if let Some(channel) = channel {
            actions.extend(self.post_now(channel, result_embed("MOTD", text, YELLOW)));
        }
        actions.extend(self.redraw_panels(|area| area == Area::Motd));
        actions
    }
}
