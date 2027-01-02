use std::time::{Duration, Instant};

use super::{Category, Definition, Level, Query, Run};
use crate::bridge::cards::{GREEN, YELLOW};
use crate::bridge::commands::{self};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::directory::INVALID_NAME;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::guild_commands::NO_ANSWER;
use crate::bridge::guild_data::guild_data_note;
use crate::bridge::guild_reads::{Answer, GuildRead};
use crate::bridge::head_places::in_code;
use crate::bridge::in_game::GameLine;
use crate::bridge::{Action, Card, CommandAnswer, Core, Requester};

pub(super) const fn query(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    level: Level,
    line: &'static str,
) -> Definition {
    Definition {
        category: match level {
            Level::Everyone => Some(Category::Guild),
            Level::Officer | Level::Admin => None,
        },
        ..Definition::new(
            name,
            title,
            description,
            level,
            Duration::from_secs(10),
            Run::Query(Query { line, learn: None }),
        )
    }
}

// A card shows at most 4000 characters, and the title needs some of them.
const MAX_OUTPUT: usize = 3900;

// A member's query, whose output the member sees.
struct MemberQuery {
    definition: &'static Definition,
    learn: Option<fn(&mut Core, &[&str])>,
    line: GameLine,
    // The line without the player, such as `g member`.
    kind: &'static str,
    // The player that the query names, if it takes one.
    player: Option<String>,
    requester: Requester,
}

// Officers' queries can show the guild's internals, so only they see them.
fn private(definition: &Definition) -> bool {
    definition.level != Level::Everyone
}

impl GuildRead for MemberQuery {
    fn line(&self) -> GameLine {
        self.line.clone()
    }

    fn kind(&self) -> &'static str {
        self.kind
    }

    fn answered(
        self: Box<Self>,
        core: &mut Core,
        answer: Option<Answer>,
        _: Instant,
    ) -> Vec<Action> {
        let card = match answer {
            Some(answer) => {
                let lines = answer.lines();
                if let Some(learn) = self.learn {
                    learn(core, &lines);
                }
                let mut text = shown(&lines);
                // A refusal of one line shows no member.
                if lines.len() > 1
                    && let Some(uuid) = self.player.as_ref().and_then(|player| core.uuid_of(player))
                    && let Some(week) = core.member_facts(uuid).week_experience()
                    && let Some(read) = core.guild_data.last()
                {
                    let note = guild_data_note(core.wall_time(read.at));
                    text.push_str(&format!("\n{week}\n{note}"));
                }
                Card::titled(self.definition.title, &text, GREEN)
            }
            None => Card::titled(self.definition.title, NO_ANSWER, YELLOW),
        };
        (*self).answer(core, card)
    }

    fn asked(&self) -> bool {
        true
    }

    fn by_officer(&self) -> bool {
        private(self.definition)
    }

    fn failed(self: Box<Self>, core: &mut Core, reason: &str, _: Instant) -> Vec<Action> {
        let card = core.command_refusal(self.definition, reason);
        (*self).answer(core, card)
    }
}

impl MemberQuery {
    fn answer(self, core: &mut Core, card: Card) -> Vec<Action> {
        let mut answer = CommandAnswer::on_discord(card);
        if private(self.definition) {
            answer = answer.private();
        }
        core.answer(self.requester, answer)
    }
}

fn shown(lines: &[&str]) -> String {
    match lines {
        [] => "Hypixel showed nothing.".to_string(),
        [line] => OutsideText::from(*line).to_string(),
        _ => code_block(lines.join("\n")),
    }
}

pub(super) fn code_block(text: String) -> String {
    let mut text = in_code(&text);
    if text.len() > MAX_OUTPUT {
        let cut = (0..=MAX_OUTPUT)
            .rev()
            .find(|&end| text.is_char_boundary(end))
            .unwrap_or(0);
        text.truncate(cut);
        text.push('…');
    }
    format!("```\n{text}\n```")
}

impl Core {
    pub(in crate::bridge) fn start_query(
        &mut self,
        definition: &'static Definition,
        argument: Option<String>,
        requester: Requester,
    ) -> Vec<Action> {
        let refused = |core: &Core, text: &str| {
            CommandAnswer::on_discord(core.command_refusal(definition, text)).private()
        };
        if !self.connections.minecraft() {
            return self.answer(requester, refused(self, NOT_CONNECTED));
        }
        let Run::Query(Query { line: base, learn }) = definition.run else {
            return vec![];
        };
        let mut asked = None;
        let line = if definition.arguments.is_empty() {
            GameLine::fixed(base)
        } else {
            let player = argument.unwrap_or_default();
            // The name goes into a guild command, so a space would add arguments.
            if !commands::valid_player_name(&player) {
                return self.answer(requester, refused(self, INVALID_NAME));
            }
            let line = GameLine::checked(format!("{base} {player}"));
            asked = Some(player);
            line
        };
        let (wait, requester) = requester.waits(private(definition));
        self.read_in_game(MemberQuery {
            definition,
            learn,
            line,
            kind: base,
            player: asked,
            requester,
        });
        wait.into_iter().collect()
    }
}
