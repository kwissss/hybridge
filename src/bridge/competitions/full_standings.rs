use std::num::NonZeroU64;
use std::time::Instant;

use crate::bridge::answer_style::decimals;
use crate::bridge::auto_ranks::DAY;
use crate::bridge::cards::{GREEN, unix};
use crate::bridge::components::{PAGE_ROWS, Paging};
use crate::bridge::{Action, Button, Card, Core, Press, Requester, Response};

use super::answers::{result_to_come, told};
use super::cards::{heading, signed_up};
use super::{Competition, Stage};

const BUTTON: &str = "standings:";

// The page that a member reads on a private card.
pub(super) struct Reading {
    page: usize,
    at: Instant,
}

// A press on "Full standings", or on Previous or Next of the private card that it opened. The
// card has the ID of the interaction that opened it.
pub(in crate::bridge) struct StandingsPress {
    competition: u64,
    turn: Option<(NonZeroU64, String)>,
}

pub(in crate::bridge) fn standings_button(id: &str) -> Option<StandingsPress> {
    let mut parts = id.strip_prefix(BUTTON)?.split(':');
    let competition = parts.next()?.parse().ok()?;
    let turn = match (parts.next(), parts.next()) {
        (Some(card), Some(action)) => Some((card.parse().ok()?, action.into())),
        _ => None,
    };
    Some(StandingsPress { competition, turn })
}

fn button(id: String, label: &'static str, disabled: bool) -> Button {
    Button {
        id,
        label,
        danger: false,
        emoji: None,
        disabled,
    }
}

pub(super) fn full_standings(competition: u64) -> Button {
    button(format!("{BUTTON}{competition}"), "Full standings", false)
}

impl Core {
    pub(in crate::bridge) fn standings_pressed(
        &mut self,
        press: Press,
        pressed: StandingsPress,
        now: Instant,
    ) -> Vec<Action> {
        let Some(competition) = self.competitions.get(pressed.competition) else {
            let gone = "This competition was cancelled, or its result is over a year old. \
                        /competition shows the latest one.";
            let answer = told(Err(gone.into())).private();
            return self.answer(Requester::press(press.interaction), answer);
        };
        if let Some(answer) = result_to_come(competition, self.wall_time(now)) {
            return self.answer(Requester::press(press.interaction), answer.private());
        }
        let board = self.standings(competition);
        let reader = self.links.of_discord(press.user).map(|link| link.uuid);
        let own = board.iter().position(|row| Some(row.uuid) == reader);
        let rows: Vec<String> = (board.iter().enumerate())
            .map(|(index, row)| {
                let row = self.standing_row(row);
                if Some(index) == own {
                    format!("{row} ← you")
                } else {
                    row
                }
            })
            .collect();
        // The rows are short, so each page has PAGE_ROWS of them.
        let first = own.map_or(0, |index| index / PAGE_ROWS);
        let (card, page) = match &pressed.turn {
            None => (press.interaction.id, first),
            Some((card, action)) => {
                let reading = self.competitions.reading.get(card);
                let shown = reading.map_or(first, |reading| reading.page);
                let turned = Paging::of_rows(&rows, shown).turned(action);
                (*card, turned.unwrap_or(shown))
            }
        };
        let paging = Paging::of_rows(&rows, page);
        let mut top = heading(competition);
        if let Some(row) = own.map(|index| &board[index]) {
            let gain = decimals(row.weight);
            top.push_str(&format!(
                "\nYou are **#{}** with {gain} coleweight.",
                row.place
            ));
        }
        let shown = if rows.is_empty() {
            signed_up(0)
        } else {
            paging.shown(&rows).join("\n")
        };
        let mut sections = vec![top, shown];
        sections.extend(self.small_print(competition, &paging));
        let answer = Card::new(GREEN, None, sections, turns(&paging, competition.id, card));
        let reading = &mut self.competitions.reading;
        reading.retain(|_, reading| now.saturating_duration_since(reading.at) < DAY);
        reading.insert(card, Reading { page, at: now });
        vec![Action::Respond {
            interaction: press.interaction,
            response: match pressed.turn {
                None => Response::PrivateCard(answer),
                Some(_) => Response::UpdateCard(answer),
            },
        }]
    }

    fn small_print(&self, competition: &Competition, paging: &Paging) -> Option<String> {
        let read = self.coleweight_gains.counted();
        let read = read.filter(|_| competition.stage == Stage::Running);
        let read = read.map(|at| format!("-# The last daily read was <t:{}:R>.", unix(at)));
        let lines: Vec<String> = paging.line().into_iter().chain(read).collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }
}

fn turns(paging: &Paging, competition: u64, card: NonZeroU64) -> Vec<Button> {
    let id = |action| format!("{BUTTON}{competition}:{card}:{action}");
    if paging.pages() == 1 {
        return Vec::new();
    }
    vec![
        button(id("prev"), "Previous", paging.number() == 1),
        button(id("next"), "Next", paging.number() == paging.pages()),
    ]
}
