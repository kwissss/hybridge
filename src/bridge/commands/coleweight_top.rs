use std::time::Instant;

use super::list::NOT_READ;
use super::skyblock::and_list;
use super::{
    Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, Run, Switch,
};
use crate::bridge::answer_style::{decimals, plural};
use crate::bridge::cards::{GREEN, unix};
use crate::bridge::coleweight_gains::{MONTH, Ranked, WEEK};
use crate::bridge::{Action, Card, CommandAnswer, Core, Key, Settings};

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

impl Core {
    fn weights_answer(&self) -> CommandAnswer {
        let board = self.coleweight_board();
        if board.is_empty() {
            return nobody("There are no coleweights yet. Hybridge reads every member once a day.");
        }
        let first: Vec<String> = (board.iter().take(SHOWN_IN_GAME))
            .map(|row| {
                let name = self.shown_name(&row.uuid);
                format!("{} at {}", name.plain(), decimals(row.weight))
            })
            .collect();
        let line = format!(
            "The coleweight leaderboard starts with {}.",
            and_list(&first)
        );
        let card = self.board_card(Vec::new(), &board, |row| decimals(row.weight));
        CommandAnswer::new(line, card)
    }

    fn gains_answer(&self, period: u32) -> CommandAnswer {
        if !self.any_gain_known() {
            return nobody(
                "Nobody has a coleweight gain yet. The first ones show after two daily reads.",
            );
        }
        let board = self.gains_board(period);
        if board.is_empty() {
            return nobody(&format!(
                "Nobody gained coleweight in the last {period} days."
            ));
        }
        // A member with less history than the others says so.
        let mark = |row: &Ranked| match self.coleweight_gains.gain(row.uuid, period) {
            Some(gain) if gain.days < period => {
                format!(" in {}", plural(gain.days.into(), "day"))
            }
            _ => String::new(),
        };
        let first: Vec<String> = (board.iter().take(SHOWN_IN_GAME))
            .map(|row| {
                let name = self.shown_name(&row.uuid);
                format!("{} by {}{}", decimals(row.weight), name.plain(), mark(row))
            })
            .collect();
        let (gains, are) = if first.len() == 1 {
            ("gain", "is")
        } else {
            ("gains", "are")
        };
        let line = format!(
            "The top coleweight {gains} of the last {period} days {are} {}.",
            and_list(&first)
        );
        let total = board.iter().map(|row| row.weight).sum();
        let total = format!(
            "The guild gained {} coleweight in the last {period} days.",
            decimals(total)
        );
        let card = self.board_card(vec![total], &board, |row| {
            format!("{}{}", decimals(row.weight), mark(row))
        });
        CommandAnswer::new(line, card)
    }

    fn board_card(
        &self,
        mut lines: Vec<String>,
        board: &[Ranked],
        value: impl Fn(&Ranked) -> String,
    ) -> Card {
        // Discord counts a list such as "1." itself, so it would hide a shared place.
        lines.extend(board.iter().take(SHOWN).map(|row| {
            let name = self.shown_name(&row.uuid);
            format!("#{} {name} · {}", row.place, value(row))
        }));
        if board.len() > SHOWN {
            lines.push(format!("and {} more.", board.len() - SHOWN));
        }
        if let Some(at) = self.coleweight_gains.counted() {
            lines.push(format!("-# The last daily read was <t:{}:R>.", unix(at)));
        }
        Card::titled(COLEWEIGHT_TOP.title, &lines.join("\n"), GREEN)
    }
}
