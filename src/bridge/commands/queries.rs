use std::time::{Duration, Instant};

use super::{Argument, Category, Definition, GUILD_MEMBER, Invocation, Kind, Level, Query, Run};
use crate::bridge::cards::{GREEN, YELLOW};
use crate::bridge::commands::{self};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::guild_data::guild_data_note;
use crate::bridge::guild_info::INFO_LINE;
use crate::bridge::guild_reads::{Answer, GuildRead};
use crate::bridge::in_game::GameLine;
use crate::bridge::runner::NO_ANSWER;
use crate::bridge::{Action, Card, CommandAnswer, Core, Requester};

const fn query(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    level: Level,
    line: &'static str,
) -> Definition {
    Definition {
        name,
        aliases: &[],
        title,
        description,
        category: match level {
            Level::Everyone => Some(Category::Guild),
            Level::Officer | Level::Admin => None,
        },
        game_help: None,
        level,
        cooldown: Duration::from_secs(10),
        arguments: &[],
        run: Run::Query(Query { line, learn: None }),
        limit: None,
        approval: None,
        link_hint: false,
        always_in_game: false,
        grantable: false,
        prefix_names: &[],
        second_words: &[],
        switch: None,
    }
}

pub const GUILD_INFO: Definition = Definition {
    run: Run::Query(Query {
        line: INFO_LINE,
        learn: Some(|core, lines| core.shown_guild.informed(lines)),
    }),
    ..query(
        "guildinfo",
        "Guild Info",
        "Show the guild's level, experience, and members",
        Level::Everyone,
        INFO_LINE,
    )
};

pub const QUEST: Definition = query(
    "quest",
    "Guild Quest",
    "Show the progress of this week's guild quest",
    Level::Everyone,
    "g quest",
);

const WEEK: &str = "week";

// Only Hypixel's list of today comes from the game, so /top runs the query itself.
const TOP_TODAY: Definition = query(
    "top",
    "Top Members",
    "List the members with the most guild experience, today or in the last 7 days",
    Level::Everyone,
    "g top",
);

pub const TOP: Definition = Definition {
    arguments: &[Argument {
        name: "period",
        description: "week for the last 7 days. Empty for today",
        max_length: 5,
        required: false,
        kind: Kind::Choice(&["today", WEEK]),
    }],
    run: Run::Discord(top),
    ..TOP_TODAY
};

fn top(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    if invocation.argument().as_deref() == Some(WEEK) {
        return core.start_top_week(invocation.requester, now);
    }
    core.start_query(&TOP_TODAY, None, invocation.requester)
}

pub const MEMBER: Definition = Definition {
    arguments: &[GUILD_MEMBER],
    ..query(
        "member",
        "Guild Member",
        "Show a guild member's rank, join date, and guild experience",
        Level::Everyone,
        "g member",
    )
};

pub const HISTORY: Definition = query(
    "history",
    "Guild History",
    "Show the guild history of the last 24 hours",
    Level::Officer,
    "g history",
);

pub const LOG: Definition = query(
    "log",
    "Guild Log",
    "Show the guild's audit log",
    Level::Officer,
    "g log",
);

pub(super) const COMMANDS: &[Definition] = &[GUILD_INFO, QUEST, TOP, MEMBER, HISTORY, LOG];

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

    fn failed(self: Box<Self>, core: &mut Core, reason: &str, _: Instant) -> Vec<Action> {
        let card = commands::failure_card(self.definition.title, reason);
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

pub(super) fn code_block(mut text: String) -> String {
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
        let refused = |text: &str| {
            CommandAnswer::on_discord(commands::failure_card(definition.title, text)).private()
        };
        if !self.connections.minecraft() {
            return self.answer(requester, refused(NOT_CONNECTED));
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
                return self.answer(requester, refused("That is not a valid player name."));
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
