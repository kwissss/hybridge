use std::time::Instant;

use super::list::NOT_READ;
use super::{
    Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, Run, Switch,
    failure_card,
};
use crate::bridge::answer_style::{decimals, plural};
use crate::bridge::board_rows::BoardRow;
use crate::bridge::bold::bold;
use crate::bridge::cards::{GREEN, unix};
use crate::bridge::coleweight_gains::{MONTH, Ranked, WEEK};
use crate::bridge::full_standings::{Board, Standings, full_button};
use crate::bridge::{Action, Card, CommandAnswer, Core, Key, PlayerUuid, Settings};

pub const COLEWEIGHT_TOP: Definition = Definition {
    aliases: &["cwtop"],
    category: Some(Category::SkyBlock),
    arguments: &[Argument {
        name: "period",
        description: "week for the last 7 days, or month for the last 30. Empty for the weight",
        max_length: 5,
        required: false,
        kind: Kind::Choice(&["week", "month"]),
    }],
    switch: Some(Switch {
        key: Key::ColeweightLeaderboards,
        is_on: Settings::leaderboards,
    }),
    ..Definition::new(
        "coleweighttop",
        "Coleweight top",
        "Show the guild by Coleweight, or by the gain of 7 or 30 days",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Answer(coleweight_top),
    )
};

const SHOWN: usize = 10;
const SHOWN_IN_GAME: usize = 5;

fn coleweight_top(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    if !core.member_list_known() {
        return core.lookup_failure(&COLEWEIGHT_TOP, invocation.requester, NOT_READ.into());
    }
    let word = invocation.argument().map(|word| word.to_lowercase());
    let period = match word.as_deref() {
        Some("week") => Some(WEEK),
        Some("month") => Some(MONTH),
        _ => None,
    };
    let answer = match period {
        Some(period) => core.gains_answer(period),
        None => core.weights_answer(),
    };
    core.answer(invocation.requester, answer)
}

fn nobody(text: &str) -> CommandAnswer {
    let card = Card::titled(COLEWEIGHT_TOP.title, text, GREEN);
    CommandAnswer::new(text.into(), card)
}

// The days of a gains board.
fn last_days(period: u32) -> String {
    format!("the last {period} days")
}

fn board_title(period: Option<u32>) -> String {
    let title = COLEWEIGHT_TOP.title;
    period.map_or(title.into(), |period| {
        format!("{title} · last {period} days")
    })
}

impl Core {
    // The rows of the board of this period, or of the weights, or why there are none.
    fn top_board(&self, period: Option<u32>) -> Result<Vec<Ranked>, String> {
        let Some(period) = period else {
            let board = self.coleweight_board();
            if board.is_empty() {
                let none = "There are no Coleweights yet. Hybridge reads every member once a day.";
                return Err(none.into());
            }
            return Ok(board);
        };
        if !self.any_gain_known() {
            let none =
                "Nobody has a Coleweight gain yet. The first ones show after two daily reads.";
            return Err(none.into());
        }
        let board = self.gains_board(period);
        if board.is_empty() {
            let days = last_days(period);
            return Err(format!("Nobody gained Coleweight in {days}."));
        }
        Ok(board)
    }

    // The days behind the gain of a member with less history than the others.
    fn short_days(&self, uuid: PlayerUuid, period: u32) -> Option<u32> {
        let gain = self.coleweight_gains.gain(uuid, period)?;
        (gain.days < period).then_some(gain.days)
    }

    fn weights_answer(&self) -> CommandAnswer {
        let board = match self.top_board(None) {
            Ok(board) => board,
            Err(none) => return nobody(&none),
        };
        let first: Vec<String> = (board.iter().take(SHOWN_IN_GAME))
            .map(|row| {
                let name = self.shown_name(&row.uuid);
                let (place, weight) = (row.place, decimals(row.weight));
                format!("#{place} {} {weight}", name.before_number())
            })
            .collect();
        let line = format!("Top Coleweight, {}", first.join(", "));
        CommandAnswer::new(line, self.top_card(&board, None))
    }

    fn gains_answer(&self, period: u32) -> CommandAnswer {
        let board = match self.top_board(Some(period)) {
            Ok(board) => board,
            Err(none) => return nobody(&none),
        };
        let first: Vec<String> = (board.iter().take(SHOWN_IN_GAME))
            .map(|row| {
                let name = self.shown_name(&row.uuid);
                let (place, gain) = (row.place, decimals(row.weight));
                let history = (self.short_days(row.uuid, period))
                    .map_or(String::new(), |days| format!(" ({days}d)"));
                format!("#{place} {} +{gain}{history}", bold(name.plain()))
            })
            .collect();
        let line = format!("Top Coleweight ({period}d), {}", first.join(", "));
        CommandAnswer::new(line, self.top_card(&board, Some(period)))
    }

    // Discord counts a list such as "1." itself, so it would hide a shared place.
    fn top_row(&self, row: &Ranked, period: Option<u32>) -> BoardRow {
        let (name, amount) = (self.shown_name(&row.uuid), decimals(row.weight));
        let history = (period.and_then(|period| self.short_days(row.uuid, period)))
            .map_or(String::new(), |days| {
                format!(" in {}", plural(days.into(), "day"))
            });
        BoardRow {
            place: format!("#{}", row.place),
            player: Some(row.uuid),
            text: format!("**{name}** · {amount}{history}"),
        }
    }

    fn top_card(&self, board: &[Ranked], period: Option<u32>) -> Card {
        let gained = period.map(|_| {
            let total = decimals(board.iter().map(|row| row.weight).sum());
            format!("The guild gained {total} Coleweight")
        });
        let left_out = board.len().saturating_sub(SHOWN);
        let others = (left_out > 0).then(|| plural(left_out as u64, "more member"));
        let read = (self.coleweight_gains.counted())
            .map(|at| format!("Last daily read <t:{}:R>", unix(at)));
        let small: Vec<String> = [gained, others, read].into_iter().flatten().collect();
        let rows: Vec<BoardRow> = (board.iter().take(SHOWN))
            .map(|row| self.top_row(row, period))
            .collect();
        let button = full_button(period.map_or(Board::Weights, Board::Gains), left_out);
        let buttons = button.into_iter().collect();
        self.board_card(&board_title(period), &rows, &small, buttons)
    }

    // The full standings, or the answer without them. The card can be older than a restart or
    // than a change of the setting.
    pub(in crate::bridge) fn top_standings(
        &self,
        period: Option<u32>,
        reader: Option<PlayerUuid>,
    ) -> Result<Standings, Box<CommandAnswer>> {
        let off = self.switched_off(&COLEWEIGHT_TOP);
        let not_read = (!self.member_list_known()).then(|| NOT_READ.into());
        if let Some(why) = off.or(not_read) {
            let card = failure_card(COLEWEIGHT_TOP.title, &why);
            return Err(Box::new(CommandAnswer::on_discord(card)));
        }
        let board = (self.top_board(period)).map_err(|none| Box::new(nobody(&none)))?;
        let own = board.iter().position(|row| Some(row.uuid) == reader);
        let mut top = format!("### {}", board_title(period));
        if let Some(row) = own.map(|index| &board[index]) {
            let (place, amount) = (row.place, decimals(row.weight));
            top.push_str(&match period {
                Some(_) => format!("\nYou are **#{place}** with a gain of {amount}."),
                None => format!("\nYou are **#{place}** with {amount} Coleweight."),
            });
        }
        Ok(Standings {
            top,
            rows: board.iter().map(|row| self.top_row(row, period)).collect(),
            own,
            note: self.daily_read(),
        })
    }
}
