use std::num::NonZeroU64;
use std::time::Instant;

use super::board_rows::{BoardRow, heads_of};
use super::cards::GREEN;
use super::coleweight_gains::{MONTH, WEEK};
use super::components::{PAGE_ROWS, Paging};
use super::private_pages::turn_buttons;
use super::{Action, Button, ButtonKind, Card, Core, Press, Requester, Response};

const BUTTON: &str = "standings:";

// A list of members by Coleweight whose card shows only the first ones.
#[derive(Clone, Copy)]
pub(super) enum Board {
    Competition(u64),
    Weights,
    // The gains of this many days.
    Gains(u32),
}

impl Board {
    fn parse(word: &str) -> Option<Self> {
        match word {
            "weights" => Some(Board::Weights),
            "week" => Some(Board::Gains(WEEK)),
            "month" => Some(Board::Gains(MONTH)),
            id => id.parse().ok().map(Board::Competition),
        }
    }

    fn word(self) -> String {
        match self {
            Board::Competition(id) => id.to_string(),
            Board::Weights => "weights".into(),
            Board::Gains(WEEK) => "week".into(),
            Board::Gains(_) => "month".into(),
        }
    }
}

// All that the private card shows of a board.
pub(super) struct Standings {
    // The title, and the place of the reader if they have one.
    pub top: String,
    pub rows: Vec<BoardRow>,
    // The row of the reader.
    pub own: Option<usize>,
    pub note: Option<String>,
}

// A press on "Full standings", or on Previous or Next of the private card that it opened.
pub(super) struct StandingsPress {
    board: Board,
    turn: Option<(NonZeroU64, String)>,
}

pub(super) fn standings_button(id: &str) -> Option<StandingsPress> {
    let mut parts = id.strip_prefix(BUTTON)?.split(':');
    let board = Board::parse(parts.next()?)?;
    let turn = match (parts.next(), parts.next()) {
        (Some(card), Some(action)) => Some((card.parse().ok()?, action.into())),
        _ => None,
    };
    Some(StandingsPress { board, turn })
}

// The button of a card that leaves out some of the board's rows.
pub(super) fn full_button(board: Board, left_out: usize) -> Option<Button> {
    (left_out > 0).then(|| Button {
        id: format!("{BUTTON}{}", board.word()),
        label: "Full standings",
        kind: ButtonKind::Grey,
        emoji: None,
        disabled: false,
    })
}

impl Core {
    pub(super) fn standings_pressed(
        &mut self,
        press: Press,
        pressed: StandingsPress,
        now: Instant,
    ) -> Vec<Action> {
        let reader = self.links.of_discord(press.user).map(|link| link.uuid);
        let standings = match pressed.board {
            Board::Competition(id) => self.competition_standings(id, reader, self.wall_time(now)),
            Board::Weights => self.top_standings(None, reader),
            Board::Gains(period) => self.top_standings(Some(period), reader),
        };
        let Standings {
            top,
            mut rows,
            own,
            note,
        } = match standings {
            Ok(standings) => standings,
            Err(answer) => {
                return self.answer(Requester::press(press.interaction), answer.private());
            }
        };
        if let Some(own) = own {
            rows[own].text.push_str(" ← you");
        }
        // The rows are short, also with their heads, so each page has PAGE_ROWS of them.
        let first = own.map_or(0, |index| index / PAGE_ROWS);
        let texts = || rows.iter().map(|row| &row.text);
        let (card, page) = match &pressed.turn {
            None => (press.interaction.id, first),
            Some((card, action)) => {
                let shown = self.private_pages.page(*card).unwrap_or(first);
                let turned = Paging::of_rows(texts(), shown).turned(action);
                (*card, turned.unwrap_or(shown))
            }
        };
        let paging = Paging::of_rows(texts(), page);
        let rows = paging.shown(&rows);
        let mut sections = vec![top, self.board_rows(rows).join("\n")];
        let small: Vec<String> = paging.line().into_iter().chain(note).collect();
        if !small.is_empty() {
            sections.push(small.join("\n"));
        }
        let board = pressed.board.word();
        let turns = turn_buttons(&paging, |action| format!("{BUTTON}{board}:{card}:{action}"));
        let answer = Card {
            waits: Some(heads_of(rows)),
            ..Card::new(GREEN, None, sections, turns)
        };
        self.private_pages.keep(card, page, now);
        vec![Action::Respond {
            interaction: press.interaction,
            response: match pressed.turn {
                None => Response::PrivateCard(answer),
                Some(_) => Response::UpdateCard(answer),
            },
        }]
    }
}
