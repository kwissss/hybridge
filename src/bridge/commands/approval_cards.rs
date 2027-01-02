// The card of an approval request, from the question to its end.
use std::num::NonZeroU64;
use std::time::{Duration, SystemTime};

use super::approvals::{APPROVE, DENY, PendingApproval};
use crate::bridge::cards::{RED, YELLOW, unix};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::durations;
use crate::bridge::editable_post::EditablePost;
use crate::bridge::officer_actions::{OfficerAction, Work};
use crate::bridge::posts::Posts;
use crate::bridge::{Action, Button, ButtonKind, Card, MessageRef, PlayerUuid, Rank};

// What the card calls the action of a command.
pub struct RequestWords {
    // In `Kick Steve from the guild?`.
    pub(super) asks: &'static str,
    // In `The kick of Steve was denied`.
    pub(super) noun: &'static str,
    // In `Kicking Steve`.
    pub(super) doing: &'static str,
    // In `Hybridge kicked Steve from the guild`.
    pub(super) done: &'static str,
    // After the player in the question and the success, with its space.
    pub(super) place: &'static str,
}

#[derive(Clone, Copy)]
pub(super) struct Answerer {
    pub(super) by: NonZeroU64,
    pub(super) at: SystemTime,
}

pub(super) enum Shown {
    // With the ID of the request.
    Open(NonZeroU64),
    Denied(Answerer),
    Expired,
    // The rest comes after an approval.
    Running,
    // The player with the Hypixel rank, if Hypixel gave it.
    Done {
        player: OutsideText,
        promoted: bool,
        color: u32,
    },
    // With the end of the ban.
    Banned(String),
    // Why, as Discord text.
    Failed(String),
    NoAnswer,
}

pub(super) struct RequestCard {
    words: &'static RequestWords,
    player: OutsideText,
    uuid: Option<PlayerUuid>,
    reason: OutsideText,
    // The rank that a /setrank gives.
    rank: Option<Rank>,
    // The length of a ban that ends.
    length: Option<Duration>,
    officer: NonZeroU64,
    expires: SystemTime,
    pub(super) approved: Option<Answerer>,
    // None once the message is gone, or when it has no name.
    pub(super) post: Option<EditablePost>,
}

fn user(id: NonZeroU64) -> String {
    format!("<@{id}>")
}

impl RequestCard {
    pub(super) fn new(action: &OfficerAction, expires: SystemTime) -> Self {
        let words = action.definition.request;
        Self {
            words: words.expect("a command that needs an approval has words for its request"),
            player: OutsideText::from(&action.player),
            uuid: action.player_uuid(),
            reason: OutsideText::from(&action.reason),
            rank: action.lower_rank.clone(),
            length: match action.work {
                Work::Ban { length } => length,
                _ => None,
            },
            officer: action.officer.asker.id,
            expires,
            approved: None,
            post: None,
        }
    }

    pub(super) fn draw(&self, shown: &Shown) -> Card {
        let RequestWords {
            asks,
            noun,
            doing,
            done,
            place,
        } = self.words;
        let player = &self.player;
        let (heading, color) = match shown {
            Shown::Open(_) => {
                let rank = self.rank.as_ref().map(|rank| format!(" to {rank}"));
                let rank = rank.unwrap_or_default();
                (format!("{asks} {player}{place}{rank}?"), YELLOW)
            }
            Shown::Denied(_) => (format!("The {noun} of {player} was denied"), RED),
            Shown::Expired => {
                let verb = asks.to_lowercase();
                (format!("The request to {verb} {player} expired"), YELLOW)
            }
            Shown::Running => (format!("{doing} {player}"), YELLOW),
            Shown::Done {
                player,
                promoted,
                color,
            } => {
                let done = if *promoted { "promoted" } else { done };
                (format!("Hybridge {done} {player}{place}"), *color)
            }
            Shown::Banned(_) => (format!("Hybridge {done} {player}{place}"), RED),
            Shown::Failed(_) => (format!("The {noun} of {player} failed"), RED),
            Shown::NoAnswer => (
                format!("Hypixel didn't answer the {noun} of {player}"),
                YELLOW,
            ),
        };
        let open = matches!(shown, Shown::Open(_));
        let mut lines = vec![format!("### {heading}")];
        if !self.reason.plain().is_empty() {
            let of = if open {
                String::new()
            } else {
                format!(" for the {noun}")
            };
            lines.push(format!("**Reason{of}** · {}", self.reason));
        }
        lines.extend(self.below_the_reason(shown));
        lines.push(self.small_line(shown));
        let buttons = match shown {
            Shown::Open(id) => buttons(*id),
            _ => Vec::new(),
        };
        Card::in_depth(color, self.uuid, vec![lines.join("\n")], buttons)
    }

    fn below_the_reason(&self, shown: &Shown) -> Vec<String> {
        match shown {
            Shown::Open(_) => {
                let length = self.length.map(durations::in_words);
                (length.into_iter())
                    .map(|length| format!("**Length** · {length}"))
                    .chain(["Another officer has to approve this.".into()])
                    .collect()
            }
            Shown::Banned(until) => vec![format!("**Until** · {until}")],
            Shown::Failed(why) => vec![format!("**Why** · {why}")],
            _ => Vec::new(),
        }
    }

    fn small_line(&self, shown: &Shown) -> String {
        let answered =
            |word: &str, Answerer { by, at }| format!("{word} by {} <t:{}:R>", user(by), unix(at));
        let end = match (shown, self.approved) {
            (Shown::Denied(denied), _) => answered("Denied", *denied),
            (Shown::Expired, _) => format!("Expired <t:{}:R>", unix(self.expires)),
            (_, Some(approved)) => answered("Approved", approved),
            (_, None) => format!("Expires <t:{}:R>", unix(self.expires)),
        };
        format!("-# Requested by {} · {end}", user(self.officer))
    }

    pub(super) fn message(&self) -> Option<MessageRef> {
        self.post.as_ref()?.message()
    }

    // Discord's answer to the post. Gives the edit that came too early, if there is one.
    pub(super) fn named(&mut self, message: Option<MessageRef>) -> Option<Action> {
        let Some(message) = message else {
            self.post = None;
            return None;
        };
        self.post.as_mut()?.named(message)
    }

    // Whether one of the messages was the card.
    pub(super) fn deleted(&mut self, messages: &[NonZeroU64]) -> bool {
        let post = (self.post).take_if(|post| post.is_one_of(messages));
        post.is_some()
    }

    // None when nothing can be edited, or while Discord has not named the message.
    pub(super) fn edit(&mut self, shown: &Shown) -> Option<Action> {
        let card = self.draw(shown);
        self.post.as_mut()?.edit(card)
    }

    pub(super) fn end(self, shown: &Shown, posts: &mut Posts) -> Option<Action> {
        let card = self.draw(shown);
        self.post?.end(card, posts)
    }
}

fn buttons(id: NonZeroU64) -> Vec<Button> {
    let button = |prefix, label, kind| Button {
        id: format!("{prefix}{id}"),
        label,
        kind,
        emoji: None,
        disabled: false,
    };
    vec![
        button(APPROVE, "Approve", ButtonKind::Green),
        button(DENY, "Deny", ButtonKind::Red),
    ]
}

// The last card of a request from before a restart, of which the store keeps only a part.
pub(super) fn restarted(request: &PendingApproval) -> Card {
    let text = format!(
        "### This request ended\n**Command** · {}\n\
         The bridge restarted, so the command did not run.\n-# Requested by {}",
        OutsideText::from(&request.command),
        user(request.officer)
    );
    Card::in_depth(YELLOW, request.player_uuid, vec![text], Vec::new())
}
