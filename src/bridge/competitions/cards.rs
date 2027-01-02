use std::time::SystemTime;

use crate::bridge::board_rows::heads_of;
use crate::bridge::bold::without_bold;
use crate::bridge::calendar;
use crate::bridge::cards::{GREEN, unix};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::full_standings::{Board, full_button};
use crate::bridge::game_answers::AfterLine;
use crate::bridge::posts::Owner;
use crate::bridge::{Action, Button, ButtonKind, Card, Chat, Core, MessageRef, Post, PostOutcome};

use super::answers::SignUp;
use super::{Competition, HOUR, Stage};

const BUTTON: &str = "competition:";
pub(super) const OVER: &str = "This competition is over.";
pub(super) const GONE: &str = "This competition is over or was cancelled.";

// A day as the page and the game show it, such as 2026-12-28.
pub(super) fn day(time: SystemTime) -> String {
    let (year, month, day) = calendar::date(time);
    format!("{year}-{month:02}-{day:02}")
}

fn buttons(id: u64, takes_sign_ups: bool) -> Vec<Button> {
    [("join", "Join"), ("leave", "Leave")]
        .map(|(action, label)| Button {
            id: format!("{BUTTON}{id}:{action}"),
            label,
            kind: if action == "leave" {
                ButtonKind::Red
            } else {
                ButtonKind::Grey
            },
            emoji: None,
            disabled: action == "join" && !takes_sign_ups,
        })
        .into()
}

// The competition and the action of a button on a card.
pub(in crate::bridge) fn competition_button(id: &str) -> Option<(Option<u64>, SignUp)> {
    let (competition, action) = id.strip_prefix(BUTTON)?.rsplit_once(':')?;
    Some((competition.parse().ok(), SignUp::parse(action)?))
}

pub(super) fn heading(competition: &Competition) -> String {
    format!("## 🏆 {}", OutsideText::from(&competition.name))
}

// The last edit of a card, which turns its buttons off.
pub(super) fn closed(
    competition: &Competition,
    message: MessageRef,
    text: &str,
    color: u32,
) -> Action {
    Action::EditMessage {
        message,
        card: closed_card(competition, text, color),
        enabled: false,
        pings: Vec::new(),
    }
}

pub(super) fn closed_card(competition: &Competition, text: &str, color: u32) -> Card {
    let section = format!("{}\n{text}", heading(competition));
    Card::new(color, None, vec![section], buttons(competition.id, true))
}

pub(super) fn signed_up(count: usize) -> String {
    match count {
        0 => "Nobody has signed up yet.".into(),
        1 => "1 member has signed up.".into(),
        count => format!("{count} members have signed up."),
    }
}

fn signed_up_in_bold(count: usize) -> String {
    let text = signed_up(count);
    match text.split_once(' ') {
        Some((number, rest)) if count > 0 => format!("**{number}** {rest}"),
        _ => text,
    }
}

impl Core {
    // How a member signs up in the game, or None while the game takes no commands.
    fn join_command(&self) -> Option<String> {
        let settings = &self.settings;
        (settings.game_commands()).then(|| format!("{}comp join", settings.command_prefix()))
    }

    pub(super) fn sign_up_hint(&self, competition: &Competition, wall: SystemTime) -> String {
        if !competition.takes_sign_ups(wall) {
            return "Sign-ups are closed.".into();
        }
        let until = match competition.sign_up_until {
            Some(last) => format!(" by the end of {} UTC", day(last)),
            None => String::new(),
        };
        match self.join_command() {
            Some(join) => format!("Sign up with {join}{until}."),
            None => format!("Sign up on Discord{until}."),
        }
    }

    // The card with the buttons of a competition without a result.
    pub(super) fn open_card(&self, competition: &Competition, wall: SystemTime) -> Card {
        let (first, end) = (unix(competition.first), unix(competition.end()));
        let mut days = match competition.stage {
            Stage::Planned => {
                format!("**Starts** · <t:{first}:F>, <t:{first}:R>\n**Ends** · <t:{end}:F>")
            }
            _ => format!("**Started** · <t:{first}:F>\n**Ends** · <t:{end}:F>, <t:{end}:R>"),
        };
        let takes_sign_ups = competition.takes_sign_ups(wall);
        if let Some(close) = competition.sign_ups_close().map(unix) {
            days.push_str(&if takes_sign_ups {
                format!("\n**Sign-ups close** · <t:{close}:F>, <t:{close}:R>")
            } else {
                format!("\n**Sign-ups closed** · <t:{close}:F>")
            });
        }
        let heading = heading(competition);
        let hint = match self.join_command() {
            Some(join) => format!("Run /link first, or type `{join}` in guild chat."),
            None => "Run /link first.".into(),
        };
        let mut sections = vec![format!("{heading}\nWho gains the most Coleweight?")];
        let mut heads = None;
        let mut buttons = buttons(competition.id, takes_sign_ups);
        if competition.stage == Stage::Running {
            let board = self.standings(competition);
            let podium = self.podium(&board);
            if !podium.is_empty() {
                let left_out = board.len() - podium.len();
                heads = Some(heads_of(&podium));
                let podium = self.board_rows(&podium).into_iter();
                let rows: Vec<String> = podium.chain(self.daily_read()).collect();
                sections.push(rows.join("\n"));
                buttons.extend(full_button(Board::Competition(competition.id), left_out));
            }
        }
        sections.push(days);
        sections.push(signed_up_in_bold(competition.players().count()));
        if takes_sign_ups {
            sections.push(format!("-# You need a linked Minecraft account. {hint}"));
        }
        Card {
            waits: heads,
            ..Card::new(GREEN, None, sections, buttons)
        }
    }

    fn stage_line(&self, competition: &Competition, wall: SystemTime) -> String {
        let begins = match competition.stage {
            Stage::Planned => format!("starts on {}", day(competition.first)),
            Stage::Running => "has started".into(),
            Stage::Ended => return without_bold(&self.result_line(competition).0),
        };
        let last = day(competition.last);
        let sign_up = self.sign_up_hint(competition, wall);
        let told = |name: &str| {
            format!(
                "{name} {begins}. Whoever gains the most Coleweight by the end of {last} UTC \
                 wins. {sign_up}"
            )
        };
        told(&self.name_that_fits(&competition.name_in_game(), told))
    }

    // The card of each stage goes out once. The post stays due until Discord has it.
    pub(super) fn post_competitions(&mut self, wall: SystemTime) -> Vec<Action> {
        let Some(channel) = self.access().guild_channel() else {
            return vec![];
        };
        let competitions = &self.competitions;
        let due: Vec<(u64, Stage, Card)> = (competitions.all.iter())
            .filter(|competition| competition.post_due && competition.tells(wall))
            .filter(|Competition { id, .. }| {
                !competitions.posting.contains_key(id) && !competitions.refused.contains(id)
            })
            .map(|competition| {
                let card = match competition.stage {
                    Stage::Ended => self.result_card(competition),
                    _ => self.open_card(competition, wall),
                };
                (competition.id, competition.stage, card)
            })
            .collect();
        let posts = due.into_iter().map(|(id, stage, card)| {
            self.competitions.shown.insert(id, card.clone());
            let post = Post::Card { channel, card };
            let (tag, action) = self.posts.post(Owner::Competition(id, stage), post);
            self.competitions.posting.insert(id, tag);
            action
        });
        posts.collect()
    }

    pub(in crate::bridge) fn competition_posted(
        &mut self,
        id: u64,
        stage: Stage,
        outcome: PostOutcome,
    ) -> Vec<Action> {
        self.competitions.posting.remove(&id);
        if outcome == PostOutcome::Failed {
            self.competitions.refused.insert(id);
            // The card before it stays the one with the buttons.
            self.competitions.shown.remove(&id);
            return vec![];
        }
        let Some(competition) = self.competitions.get(id) else {
            return vec![];
        };
        if stage == Stage::Ended {
            match outcome.message() {
                Some(message) => self.competitions.results.push((id, message)),
                None => {
                    self.competitions.shown.remove(&id);
                }
            }
            let saved = self.competitions.change(id, |competition| {
                competition.post_due = false;
            });
            return saved.into_iter().collect();
        }
        if competition.stage == Stage::Ended {
            let message = outcome.message();
            let last = message.map(|message| closed(competition, message, OVER, GREEN));
            return last.into_iter().collect();
        }
        let old = competition.card.map(|old| {
            let text = "This competition has started. Its new card is below.";
            closed(competition, old, text, GREEN)
        });
        let saved = self.competitions.change(id, |competition| {
            competition.card = outcome.message();
            // The competition can go on to its next stage while Discord posts the card.
            competition.post_due = competition.stage != stage;
        });
        saved.into_iter().chain(old).collect()
    }

    // Each card with buttons shows the state of its competition. A card is edited once after a
    // start too, because a stop can lose an edit. The gains of a round go out in one edit after
    // it, and those of the last one with the result. The standings hold only members of the guild,
    // so the card of a running competition waits for the member list.
    pub(super) fn edit_competition_cards(&mut self, wall: SystemTime) -> Vec<Action> {
        let competitions = &self.competitions;
        let members_read = self.member_list_known() && !self.member_list_finding();
        let changed: Vec<(u64, MessageRef, Card)> = (competitions.all.iter())
            .filter(|competition| competition.open(wall))
            .filter(|competition| competition.stage == Stage::Planned || members_read)
            .filter(|Competition { id, .. }| {
                !competitions.posting.contains_key(id) && !self.card_gets_heads(*id)
            })
            .filter_map(|competition| {
                let message = competition.card?;
                let card = self.open_card(competition, wall);
                let shown = competitions.shown.get(&competition.id) == Some(&card);
                (!shown && self.access().can_edit_in(message.channel)).then_some((
                    competition.id,
                    message,
                    card,
                ))
            })
            .collect();
        let edits = changed.into_iter().map(|(id, message, card)| {
            self.competitions.shown.insert(id, card.clone());
            Action::EditMessage {
                message,
                card,
                enabled: true,
                pings: Vec::new(),
            }
        });
        edits.collect()
    }

    // Each edit holds up the posts behind it, so a card gets its missing heads in one edit, after
    // the last of them came or failed.
    fn card_gets_heads(&self, id: u64) -> bool {
        let shown = self.competitions.shown.get(&id);
        shown.is_some_and(|card| self.row_heads_uploading(card))
    }

    // Only the heads of a result can change. The list of the app's emojis can come after the post,
    // and an edit can start an upload, so the result stays until no head is missing, apart from those that failed.
    pub(super) fn edit_results(&mut self) -> Vec<Action> {
        let mut edits = Vec::new();
        for (id, message) in std::mem::take(&mut self.competitions.results) {
            if self.card_gets_heads(id) {
                self.competitions.results.push((id, message));
                continue;
            }
            let shown = self.competitions.shown.remove(&id);
            let Some(competition) = self.competitions.get(id) else {
                continue;
            };
            if !self.access().can_edit_in(message.channel) {
                continue;
            }
            let card = self.result_card(competition);
            let changed = shown.as_ref() != Some(&card);
            if changed {
                edits.push(Action::EditMessage {
                    message,
                    card: card.clone(),
                    enabled: true,
                    pings: Vec::new(),
                });
            }
            if changed || self.row_heads_missing(&card) {
                self.competitions.shown.insert(id, card);
                self.competitions.results.push((id, message));
            }
        }
        edits
    }

    // The line of each stage goes out once, and waits up to an hour until the bridge account can
    // speak and the send queue has room for it.
    pub(super) fn say_competitions(&mut self, wall: SystemTime) -> Vec<Action> {
        let competitions = &mut self.competitions;
        let old: Vec<u64> = (competitions.all.iter())
            .filter(|competition| competition.line_due.is_some_and(|at| at + HOUR <= wall))
            .map(|competition| competition.id)
            .collect();
        let dropped: Vec<Action> = (old.into_iter())
            .filter_map(|id| competitions.change(id, |competition| competition.line_due = None))
            .collect();
        if !self.connections.minecraft() || !self.bridge_account.can_speak() {
            return dropped;
        }
        let due: Vec<(u64, Stage, String)> = (self.competitions.all.iter())
            .filter(|competition| competition.line_due.is_some() && competition.tells(wall))
            .filter(|competition| !self.competitions.queued.contains(&competition.id))
            .map(|competition| {
                (
                    competition.id,
                    competition.stage,
                    self.stage_line(competition, wall),
                )
            })
            .collect();
        for (id, stage, line) in due {
            self.competitions.queued.insert(id);
            self.say_in_game(Chat::Guild, &line, AfterLine::Competition(id, stage));
        }
        dropped
    }

    pub(in crate::bridge) fn competition_line_unsent(&mut self, id: u64) {
        self.competitions.queued.remove(&id);
    }

    pub(in crate::bridge) fn competition_line_done(
        &mut self,
        id: u64,
        stage: Stage,
    ) -> Option<Action> {
        self.competitions.queued.remove(&id);
        self.competitions.change(id, |competition| {
            competition.line_due.take_if(|_| competition.stage == stage);
        })
    }
}
