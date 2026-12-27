use std::time::Instant;

use super::list::NOT_READ;
use super::skyblock::and_list;
use super::{
    Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, Run, Switch,
    failure_card,
};
use crate::bridge::answer_style::{decimals, plural};
use crate::bridge::bold::bold;
use crate::bridge::cards::GREEN;
use crate::bridge::coleweight_gains::{MONTH, Ranked, WEEK};
use crate::bridge::full_standings::{Board, Standings, full_button};
use crate::bridge::{Action, Card, CommandAnswer, Core, Key, PlayerUuid, Settings};

pub const COLEWEIGHT_TOP: Definition = Definition {
    name: "coleweighttop",
    aliases: &[],
    title: "Coleweight top",
    description: "Show the guild by coleweight, or by the gain of 7 or 30 days",
    category: Some(Category::SkyBlock),
    game_help: None,
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[Argument {
        name: "period",
        description: "week for the last 7 days, or month for the last 30. Empty for the weight",
        max_length: 5,
        required: false,
        kind: Kind::Choice(&["week", "month"]),
    }],
    run: Run::Answer(coleweight_top),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: Some(Switch {
        key: Key::ColeweightLeaderboards,
        is_on: Settings::leaderboards,
    }),
};

const SHOWN: usize = 10;
const SHOWN_IN_GAME: usize = 3;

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

impl Core {
    // The rows of the board of this period, or of the weights, or why there are none.
    fn top_board(&self, period: Option<u32>) -> Result<Vec<Ranked>, String> {
        let Some(period) = period else {
            let board = self.coleweight_board();
            if board.is_empty() {
                let none = "There are no coleweights yet. Hybridge reads every member once a day.";
                return Err(none.into());
            }
            return Ok(board);
        };
        if !self.any_gain_known() {
            let none =
                "Nobody has a coleweight gain yet. The first ones show after two daily reads.";
            return Err(none.into());
        }
        let board = self.gains_board(period);
        if board.is_empty() {
            let days = last_days(period);
            return Err(format!("Nobody gained coleweight in {days}."));
        }
        Ok(board)
    }

    // A member with less history than the others says so.
    fn short_history(&self, uuid: PlayerUuid, period: Option<u32>) -> String {
        let gain = period.and_then(|period| self.coleweight_gains.gain(uuid, period));
        match gain.zip(period) {
            Some((gain, period)) if gain.days < period => {
                format!(" in {}", plural(gain.days.into(), "day"))
            }
            _ => String::new(),
        }
    }

    fn weights_answer(&self) -> CommandAnswer {
        let board = match self.top_board(None) {
            Ok(board) => board,
            Err(none) => return nobody(&none),
        };
        let first: Vec<String> = (board.iter().take(SHOWN_IN_GAME))
            .map(|row| {
                let name = self.shown_name(&row.uuid);
                format!("{} at {}", bold(name.plain()), decimals(row.weight))
            })
            .collect();
        let line = format!(
            "The coleweight leaderboard starts with {}.",
            and_list(&first)
        );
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
                let history = self.short_history(row.uuid, Some(period));
                format!(
                    "{} by {}{history}",
                    decimals(row.weight),
                    bold(name.plain())
                )
            })
            .collect();
        let (gains, are) = if first.len() == 1 {
            ("gain", "is")
        } else {
            ("gains", "are")
        };
        let line = format!(
            "The top coleweight {gains} of {} {are} {}.",
            last_days(period),
            and_list(&first)
        );
        CommandAnswer::new(line, self.top_card(&board, Some(period)))
    }

    // Discord counts a list such as "1." itself, so it would hide a shared place.
    fn top_row(&self, row: &Ranked, period: Option<u32>) -> String {
        let (name, amount) = (self.shown_name(&row.uuid), decimals(row.weight));
        let history = self.short_history(row.uuid, period);
        format!("#{} **{name}** · {amount}{history}", row.place)
    }

    fn top_card(&self, board: &[Ranked], period: Option<u32>) -> Card {
        let total = period.map(|period| {
            let total = decimals(board.iter().map(|row| row.weight).sum());
            let days = last_days(period);
            format!("The guild gained {total} coleweight in {days}.")
        });
        let mut lines: Vec<String> = total.into_iter().collect();
        lines.extend((board.iter().take(SHOWN)).map(|row| self.top_row(row, period)));
        let left_out = board.len().saturating_sub(SHOWN);
        if left_out > 0 {
            lines.push(format!("and {left_out} more."));
        }
        lines.extend(self.daily_read());
        let button = full_button(period.map_or(Board::Weights, Board::Gains), left_out);
        Card {
            buttons: button.into_iter().collect(),
            ..Card::titled(COLEWEIGHT_TOP.title, &lines.join("\n"), GREEN)
        }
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
        let mut top = format!("**{}**", COLEWEIGHT_TOP.title);
        if let Some(period) = period {
            top.push_str(&format!("\nThe gains of {}.", last_days(period)));
        }
        if let Some(row) = own.map(|index| &board[index]) {
            let (place, amount) = (row.place, decimals(row.weight));
            top.push_str(&match period {
                Some(_) => format!("\nYou are **#{place}** with a gain of {amount}."),
                None => format!("\nYou are **#{place}** with {amount} coleweight."),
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
