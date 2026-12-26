use std::time::{Duration, Instant};

use super::queries::code_block;
use super::{
    Argument, Definition, Invocation, Kind, Level, Run, audit_entry, failure_card, written,
};
use crate::bridge::cards::{GREEN, RED, YELLOW};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::in_game::GameLine;
use crate::bridge::runner::STOPPED;
use crate::bridge::send_queue::LineId;
use crate::bridge::{Action, Caller, Card, Chat, CommandAnswer, Core, DiscordMessage, Requester};

// How long after the send the game's lines count as the answer. Hypixel does not say which line
// answers which command.
const WINDOW: Duration = Duration::from_secs(2);

const NO_LINE: &str = "No line came from the game in 2 seconds.";
const TOO_LONG: &str = "The line is too long for the game. Shorten it.";

pub const RAW: Definition = Definition {
    name: "raw",
    aliases: &[],
    title: "Raw Command",
    description: "Send any line into the game as the bridge account",
    category: None,
    game_help: None,
    level: Level::Admin,
    cooldown: Duration::ZERO,
    arguments: &[Argument {
        name: "line",
        description: "The game command without the first /, such as g online",
        max_length: 255,
        required: true,
        kind: Kind::Text,
    }],
    run: Run::Private(raw),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

// Only a debug setting turns these on, so `all` leaves them out.
pub(super) const COMMANDS: &[Definition] = &[RAW];

// A raw line that waits in the send queue, or that went out and gathers the game's lines.
struct RawLine {
    queued: LineId,
    requester: Requester,
    sent: Option<Instant>,
    // As the game sent them, with the dividers and the empty lines, because an admin copies them
    // as a test fixture.
    answer: Vec<String>,
}

#[derive(Default)]
pub(in crate::bridge) struct RawLines(Vec<RawLine>);

impl RawLines {
    pub(in crate::bridge) fn came(&mut self, text: &str) {
        for line in self.0.iter_mut().filter(|line| line.sent.is_some()) {
            line.answer.push(text.into());
        }
    }

    // False when the line is no raw line. One that Hypixel refused for speed goes out twice.
    pub(in crate::bridge) fn sent(&mut self, queued: LineId, now: Instant) -> bool {
        let line = self.0.iter_mut().find(|line| line.queued == queued);
        line.map(|line| line.sent = Some(now)).is_some()
    }
}

fn raw(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let Caller::Discord(member) = invocation.caller else {
        return vec![];
    };
    let command = OutsideText::from(written(invocation.definition, &invocation.arguments));
    let audit = |text: &str, color: u32| {
        let entry = audit_entry(RAW.title, member, &command.to_string(), text, color);
        Action::audit(entry)
    };
    let typed = invocation.argument().unwrap_or_default();
    let typed = typed.trim();
    let line = match typed.strip_prefix('/').unwrap_or(typed) {
        _ if !core.connections.minecraft() => Err(NOT_CONNECTED),
        "" => Err("Type a line, such as g online."),
        typed => GameLine::raw(typed).map_err(|_| TOO_LONG),
    };
    let line = match line {
        Ok(line) => line,
        Err(reason) => {
            let refused = CommandAnswer::on_discord(failure_card(RAW.title, reason)).private();
            let mut actions = core.answer(invocation.requester, refused);
            actions.push(audit(reason, RED));
            return actions;
        }
    };
    let queued = core.send_queue.push_raw(line);
    let (wait, requester) = invocation.requester.waits(true);
    core.raw_lines.0.push(RawLine {
        queued,
        requester,
        sent: None,
        answer: Vec::new(),
    });
    wait.into_iter().chain([audit("", GREEN)]).collect()
}

// A fence in a player's message would end the block, and Discord would format what follows it.
fn verbatim(lines: &[String]) -> String {
    code_block(lines.join("\n").replace('`', "`\u{200b}"))
}

impl Core {
    // A webhook cannot use a slash command, so a live test types this one. Discord sends the ID of
    // the webhook as the author of its messages. The log shows the answer.
    pub(in crate::bridge) fn test_webhook_raw(
        &mut self,
        message: &DiscordMessage,
        chat: Chat,
        now: Instant,
    ) -> Option<Vec<Action>> {
        let line = message.content.strip_prefix("/raw ")?;
        if !self.settings.raw_commands() || self.settings.test_webhook() != Some(message.user) {
            return None;
        }
        let caller = Caller::Discord(message.user);
        let invocation = Invocation {
            requester: Requester::unanswered(),
            ..Invocation::in_game(&RAW, vec![line.into()], caller, chat)
        };
        Some(raw(self, invocation, now))
    }

    pub(in crate::bridge) fn raw_lines_tick(&mut self, now: Instant) -> Vec<Action> {
        let late = self.send_queue.late(now);
        let ended = self.raw_lines.0.extract_if(.., |line| match line.sent {
            Some(sent) => now >= sent + WINDOW,
            None => late.contains(&line.queued),
        });
        let ended: Vec<RawLine> = ended.collect();
        let mut actions = Vec::new();
        for line in ended {
            // One that Hypixel refused for speed waits again, and after its card it must not go.
            self.send_queue.remove(line.queued);
            let card = if line.sent.is_none() {
                failure_card(RAW.title, self.late_reason())
            } else if line.answer.is_empty() {
                Card::titled(RAW.title, NO_LINE, YELLOW)
            } else {
                Card::titled(RAW.title, &verbatim(&line.answer), GREEN)
            };
            actions.extend(self.answer_raw(line.requester, card));
        }
        actions
    }

    pub(in crate::bridge) fn raw_lines_stopped(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        for line in std::mem::take(&mut self.raw_lines).0 {
            let card = if line.answer.is_empty() {
                failure_card(RAW.title, STOPPED)
            } else {
                Card::titled(RAW.title, &verbatim(&line.answer), GREEN)
            };
            actions.extend(self.answer_raw(line.requester, card));
        }
        actions
    }

    fn answer_raw(&mut self, requester: Requester, card: Card) -> Vec<Action> {
        self.answer(requester, CommandAnswer::on_discord(card).private())
    }
}
