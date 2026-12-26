use std::num::NonZeroU64;
use std::time::Instant;

use crate::bridge::cards::unix;
use crate::bridge::commands::Level;
use crate::bridge::components::Parts;
use crate::bridge::disabled::notice;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use crate::bridge::panel_view::{Block, PanelButton, Style, page_button};
use crate::bridge::{Core, FormField, Mark, PanelResponse, Press};

use super::cards::day;
use super::planning::all_days;
use super::{Competition, Stage};

const LONGEST_NAME: u16 = 40;
const LAST_DAY: &str = "Last day, which counts in full";
const SIGN_UP_UNTIL: &str = "Last day to sign up (optional)";

pub(in crate::bridge) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            let next = core.open_competitions().min_by_key(|one| one.first);
            let state = match next {
                None => "None planned".into(),
                Some(next) if next.stage == Stage::Running => format!("{} is running", next.name),
                Some(next) => format!("{} starts on {} UTC", next.name, day(next.first)),
            };
            format!("Competitions\n{}", OutsideText::from(state))
        },
        button: "Edit",
    }),
    control: |core, pressed| {
        core.competitions_control(pressed.panel, pressed.action, pressed.press, pressed.now)
    },
    ..Page::new(
        "competitions",
        Level::Admin,
        Mark::PageCompetitions,
        Blocks::Own(|core, panel, _| core.competitions_page(panel)),
    )
};

#[derive(Default)]
pub(in crate::bridge) struct CompetitionsView {
    // The competition that the page asks about before it cancels it.
    cancels: Option<u64>,
    // The competition whose players the page changes.
    players: Option<u64>,
}

impl Core {
    fn competitions_page(&self, panel: NonZeroU64) -> Parts<'_> {
        let heading = "## Competitions\nMembers compete for the most coleweight.";
        let mut parts = Parts::from(vec![
            Block::Text(heading.into()),
            Block::Divider { big: false },
        ]);
        if !self.settings.leaderboards() {
            let quote = parts.mark_problem_and_quote(&notice(
                &self.mark(Mark::Warning),
                "Competitions are off",
                "until the coleweight leaderboards are on. Turn them on under Chat › Commands.",
            ));
            parts.push(Block::Text(quote));
            return parts;
        }
        let view = self.panels.view::<CompetitionsView>(panel);
        let mut open: Vec<&Competition> = self.open_competitions().collect();
        open.sort_by_key(|competition| competition.first);
        if open.is_empty() {
            parts.push(Block::Text("No competition is planned.".into()));
        }
        for competition in open {
            let id = Some(competition.id);
            parts.extend(match view {
                Some(view) if view.players == id => self.players_blocks(panel, competition),
                Some(view) if view.cancels == id => cancel_blocks(panel, competition),
                _ => competition_blocks(panel, competition),
            });
        }
        parts.push(Block::Section {
            text: "**Plan a competition**\nAsks for the name and the days.".into(),
            button: competitions_button(panel, "plan", "Plan", Style::Secondary),
        });
        parts
    }

    fn competitions_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        press: &Press,
        now: Instant,
    ) -> Answer {
        let (action, id) = match action.split_once(':') {
            Some((action, id)) => (action, id.parse().ok()),
            None => (action, None),
        };
        let answer =
            |changed: Result<_, String>| changed.map_or_else(Answer::Refusal, Answer::Redraw);
        match (action, id) {
            ("plan", _) => {
                let today = day(self.wall_time(now));
                form(
                    panel,
                    "save",
                    "Plan a competition",
                    plan_fields(&today, None),
                )
            }
            ("save", _) => answer(self.plan_competition(panel, press, now)),
            ("change", Some(id)) => {
                let today = day(self.wall_time(now));
                let fields = match self.competitions.get(id) {
                    Some(open) if open.stage == Stage::Planned => plan_fields(&today, Some(open)),
                    Some(open) if open.stage == Stage::Running => {
                        let label = "Last day in UTC, which counts in full";
                        vec![field(label, 10, day(open.last)), sign_up_field(Some(open))]
                    }
                    _ => return Answer::Redraw(vec![]),
                };
                let action = format!("changed:{id}");
                form(panel, &action, "Change the competition", fields)
            }
            ("changed", Some(id)) => answer(self.change_competition(id, panel, press, now)),
            ("remove" | "readmit", Some(id)) => {
                let (done, title) = match action {
                    "remove" => ("removed", "Remove a player"),
                    _ => ("readmitted", "Let a player back"),
                };
                let fields = vec![field("Minecraft name", 16, String::new())];
                form(panel, &format!("{done}:{id}"), title, fields)
            }
            ("removed", Some(id)) => answer(self.change_player(id, true, panel, press, now)),
            ("readmitted", Some(id)) => answer(self.change_player(id, false, panel, press, now)),
            ("cancelled", Some(id)) => {
                Answer::Redraw(self.cancel_competition(id, panel, press, now))
            }
            _ => {
                if let Some(view) = self.panels.view_mut::<CompetitionsView>(panel) {
                    view.cancels = id.filter(|_| action == "cancel");
                    view.players = id.filter(|_| action == "players");
                }
                Answer::Redraw(vec![])
            }
        }
    }
}

fn cancel_blocks(panel: NonZeroU64, competition: &Competition) -> [Block; 2] {
    let name = OutsideText::from(&competition.name);
    let cancelled = format!("cancelled:{}", competition.id);
    [
        Block::Text(format!("Cancel **{name}**? Its sign-ups and gains go.")),
        Block::Buttons(vec![
            competitions_button(panel, &cancelled, "Yes, cancel it", Style::Danger),
            competitions_button(panel, "keep", "Keep it", Style::Secondary),
        ]),
    ]
}

fn competition_blocks(panel: NonZeroU64, competition: &Competition) -> [Block; 2] {
    let id = competition.id;
    let name = OutsideText::from(&competition.name);
    let (first, end) = (unix(competition.first), unix(competition.end()));
    let when = match competition.stage {
        Stage::Planned => format!("starts <t:{first}:R>"),
        _ => format!("ends <t:{end}:R>"),
    };
    let signed_up = match competition.players().count() {
        0 => "nobody signed up yet".into(),
        count => format!("{count} signed up"),
    };
    let days = all_days(
        competition.first,
        competition.last,
        competition.sign_up_until,
    );
    let button = |action: &str, label: &str, style: Style| {
        competitions_button(panel, &format!("{action}:{id}"), label, style)
    };
    [
        Block::Text(format!("**{name}** {when}\n-# {days} · {signed_up}")),
        Block::Buttons(vec![
            button("change", "Change", Style::Secondary),
            button("players", "Players", Style::Secondary),
            button("cancel", "Cancel", Style::Danger),
        ]),
    ]
}

pub(super) fn competitions_button(
    panel: NonZeroU64,
    action: &str,
    label: &str,
    style: Style,
) -> PanelButton {
    page_button(panel, Area::Competitions, action, label, style)
}

fn form(panel: NonZeroU64, action: &str, title: &str, fields: Vec<FormField>) -> Answer {
    Answer::Form(PanelResponse::Form {
        id: Control::Page(Area::Competitions, action.into()).id(panel),
        title: title.into(),
        fields,
    })
}

fn plan_fields(today: &str, competition: Option<&Competition>) -> Vec<FormField> {
    let value = |text: fn(&Competition) -> String| competition.map(text).unwrap_or_default();
    let first = format!("First day in UTC, such as {today}");
    vec![
        field("Name", LONGEST_NAME, value(|one| one.name.clone())),
        field(&first, 10, value(|one| day(one.first))),
        field(LAST_DAY, 10, value(|one| day(one.last))),
        sign_up_field(competition),
    ]
}

fn sign_up_field(competition: Option<&Competition>) -> FormField {
    let until = competition.and_then(|one| one.sign_up_until);
    FormField {
        required: false,
        ..field(SIGN_UP_UNTIL, 10, until.map(day).unwrap_or_default())
    }
}

fn field(label: &str, max_length: u16, value: String) -> FormField {
    FormField {
        label: label.into(),
        value,
        long: false,
        max_length,
        required: true,
    }
}
