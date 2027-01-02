use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::commands::failure_card;
use super::connection::NOT_CONNECTED;
use super::discord_text::OutsideText;
use super::events::GameMenu;
use super::log_entry::LogEntry;
use super::panel_pages::Control;
use super::panel_view::{Block, Style, button};
use super::send_queue::LineId;
use super::{Action, Card, CommandAnswer, Core, GREEN, Mark, Press, RED, Requester, YELLOW};

// The name of Hypixel's item, and the title of the replies.
const TITLE: &str = "Private Message Privacy";
const MENU: &str = "Social Settings";
// Starts the text line of the current value.
const CURRENT: char = '➠';

const WARNING: &str = "The bridge account leaves Limbo, opens a menu in a lobby, and clicks in it. \
    Hypixel has published no permission for this. It can lead to a ban of the account.";
const STARTED: &str = "Started. The result shows here within a minute.";
const CLOSED: &str = "The menu closed or changed before the click.";
const BUSY: &str = "The bridge is already on it. Try again in a minute.";

// The next step of a stop.
struct Next {
    // Also says where the account is, unless the reason does.
    reply: &'static str,
    // For the entry.
    to_do: &'static str,
}

const RETRY: Next = Next {
    reply: "The bridge account goes back to Limbo, so try again in a minute.",
    to_do: "Try again in a minute.",
};
// Without location events, each run ends like this.
const RETRY_NO_LOBBY: Next = Next {
    reply: "The bridge account goes back to Limbo, so try again in a minute. If it happens again, use /privacy in the game on that account.",
    to_do: "Try again in a minute. If it happens again, use `/privacy` in the game on the bridge account.",
};
const RETRY_NOW: Next = Next {
    reply: "Try again.",
    to_do: "Try again.",
};
const RETRY_CONNECTED: Next = Next {
    reply: "Try again once the bridge is connected.",
    to_do: "Try again once the bridge is connected.",
};
// Another run would find the same menu.
const BY_HAND: Next = Next {
    reply: "The bridge account goes back to Limbo. Use /privacy in the game on that account instead.",
    to_do: "Use `/privacy` in the game on the bridge account.",
};

// Each counts from when the line went out.
const LOBBY_WAIT: Duration = Duration::from_secs(10);
const MENU_WAIT: Duration = Duration::from_secs(5);
const CLICK_WAIT: Duration = Duration::from_secs(5);
// Counts from when the menu came.
const CLICK_PAUSE: Duration = Duration::from_secs(2);
// Counts from the press.
const RUN_LIMIT: Duration = Duration::from_secs(60);
// Hypixel can send no location event for the way back, and guild commands must not wait for it
// forever.
const RETURN_LIMIT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Privacy {
    None,
    Max,
    High,
    Medium,
    Low,
}

impl Privacy {
    const ALL: [Privacy; 5] = [
        Privacy::None,
        Privacy::Max,
        Privacy::High,
        Privacy::Medium,
        Privacy::Low,
    ];

    fn name(self) -> &'static str {
        match self {
            Privacy::None => "None",
            Privacy::Max => "Max",
            Privacy::High => "High",
            Privacy::Medium => "Medium",
            Privacy::Low => "Low",
        }
    }

    fn from_name(name: &str) -> Option<Privacy> {
        Privacy::ALL.into_iter().find(|value| value.name() == name)
    }

    fn next(self) -> Privacy {
        match self {
            Privacy::None => Privacy::Max,
            Privacy::Max => Privacy::High,
            Privacy::High => Privacy::Medium,
            Privacy::Medium => Privacy::Low,
            Privacy::Low => Privacy::None,
        }
    }
}

struct Shown {
    container: i32,
    slot: u16,
    value: Privacy,
    came: Instant,
}

// A line of the run, which can wait in the send queue for the answer to a chat line.
struct OwnLine {
    id: LineId,
    sent: Option<Instant>,
}

impl OwnLine {
    fn unanswered(&self, wait: Duration, now: Instant) -> bool {
        self.sent.is_some_and(|sent| now >= sent + wait)
    }
}

enum Stage {
    // For the answers of the guild commands and the guild reads that went out, and for the first
    // lines of a login.
    Waiting,
    Leaving(OwnLine),
    Opening(OwnLine),
    Reading(Shown),
    // Hypixel confirms a click with a line and opens the menu again, in either order.
    Clicked {
        at: Instant,
        next: Privacy,
        confirmed: bool,
        shown: Option<Shown>,
    },
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    OnItsWayBack,
    InLimbo,
    Offline,
}

struct Run {
    requester: Requester,
    admin: NonZeroU64,
    started: Instant,
    stage: Stage,
    // The container of the menu that is open, whichever menu it is.
    open: Option<i32>,
    first: Option<Privacy>,
    last: Option<Privacy>,
}

// The run that sets Private Message Privacy of the bridge account to None. Hypixel changes the
// value only in a menu, and it opens the menu only in a lobby. One run goes at a time.
#[derive(Default)]
pub(super) struct MessagePrivacy {
    run: Option<Run>,
    returning: Option<Instant>,
}

impl MessagePrivacy {
    pub(super) fn sent(&mut self, id: LineId, now: Instant) {
        if let Some(Run {
            stage: Stage::Leaving(line) | Stage::Opening(line),
            ..
        }) = &mut self.run
            && line.id == id
        {
            line.sent = Some(now);
        }
    }

    pub(super) fn keeps_in_lobby(&self) -> bool {
        (self.run.as_ref()).is_some_and(|run| !matches!(run.stage, Stage::Waiting))
    }

    // In a lobby, a guild read would take lines of lobby chat into its answer.
    pub(super) fn holds_commands(&self) -> bool {
        self.run.is_some() || self.returning.is_some()
    }

    pub(super) fn menu_closed(&mut self) {
        if let Some(run) = &mut self.run {
            run.open = None;
        }
    }
}

// The value in the text line of the item that marks it, such as "➠ None (Anyone)".
// The error says what the menu shows instead.
fn shown(menu: &GameMenu, now: Instant) -> Result<Shown, String> {
    let item = (menu.items.iter())
        .find(|item| item.name == TITLE)
        .ok_or_else(|| format!("The menu has no {TITLE}."))?;
    let marked = (item.lines.iter())
        .find_map(|line| line.strip_prefix(CURRENT))
        .ok_or_else(|| format!("The menu marks no value of {TITLE}."))?;
    let name = marked.split('(').next().unwrap_or_default().trim();
    let value = Privacy::from_name(name).ok_or_else(|| {
        let name = OutsideText::from(name);
        format!("The menu shows an unknown value of {TITLE}, {name}.")
    })?;
    Ok(Shown {
        container: menu.container,
        slot: item.slot,
        value,
        came: now,
    })
}

impl Core {
    pub(super) fn message_privacy_blocks(&self, panel: NonZeroU64) -> Vec<Block> {
        if self.panels.asks(panel) == Some(&Control::MessagePrivacy) {
            return vec![
                Block::Text(WARNING.into()),
                Block::Buttons(vec![
                    button(
                        panel,
                        Control::ConfirmMessagePrivacy,
                        "Allow",
                        Style::Danger,
                    ),
                    button(
                        panel,
                        Control::CancelMessagePrivacy,
                        "Cancel",
                        Style::Secondary,
                    ),
                ]),
            ];
        }
        vec![Block::Section {
            text: "**Let anyone message the bridge account**\n\
                Sets its Private Message Privacy to None in the game."
                .into(),
            button: button(panel, Control::MessagePrivacy, "Allow", Style::Danger),
        }]
    }

    pub(super) fn message_privacy_refused(&mut self, press: &Press) -> Option<Vec<Action>> {
        let why = if self.message_privacy.holds_commands() {
            BUSY
        } else if !self.connections.minecraft() {
            NOT_CONNECTED
        } else {
            return None;
        };
        let requester = Requester::press(press.interaction.clone());
        let refused = CommandAnswer::on_discord(failure_card(TITLE, why)).private();
        Some(self.answer(requester, refused))
    }

    pub(super) fn start_message_privacy(
        &mut self,
        panel: NonZeroU64,
        press: &Press,
        now: Instant,
    ) -> Vec<Action> {
        if let Some(refused) = self.message_privacy_refused(press) {
            return refused;
        }
        self.panels.end_question(panel);
        let requester = Requester::press(press.interaction.clone());
        let started = CommandAnswer::on_discord(Card::titled(TITLE, STARTED, YELLOW)).private();
        let (actions, requester) = self.answer_kept(requester, started);
        self.message_privacy.run = Some(Run {
            requester,
            admin: press.user,
            started: now,
            stage: Stage::Waiting,
            open: None,
            first: None,
            last: None,
        });
        actions
    }

    pub(super) fn message_privacy_tick(&mut self, now: Instant) -> Vec<Action> {
        (self.message_privacy.returning).take_if(|since| now >= *since + RETURN_LIMIT);
        let Some(run) = &mut self.message_privacy.run else {
            return vec![];
        };
        if now >= run.started + RUN_LIMIT {
            return self.stop_message_privacy("The run took longer than 60 seconds.", now);
        }
        let saw = match &run.stage {
            Stage::Waiting
                if self.runner.went_out().next().is_none()
                    && !self.login_language.goes_on(&self.send_queue) =>
            {
                self.drop_waiting_limbo();
                self.send_for_message_privacy("lobby", Stage::Leaving);
                return vec![];
            }
            Stage::Leaving(line) if line.unanswered(LOBBY_WAIT, now) => {
                let saw = "The bridge account didn't reach a lobby in 10 seconds.";
                let place = Place::OnItsWayBack;
                return self.stop_message_privacy_at(saw, &RETRY_NO_LOBBY, place, now);
            }
            Stage::Opening(line) if line.unanswered(MENU_WAIT, now) => {
                "Hypixel didn't open the menu in 5 seconds."
            }
            Stage::Reading(shown) if now >= shown.came + CLICK_PAUSE => {
                if run.open == Some(shown.container) {
                    let click = Action::ClickInGameMenu {
                        container: shown.container,
                        slot: shown.slot,
                    };
                    run.stage = Stage::Clicked {
                        at: now,
                        next: shown.value.next(),
                        confirmed: false,
                        shown: None,
                    };
                    return vec![click];
                }
                CLOSED
            }
            Stage::Clicked { at, confirmed, .. } if now >= *at + CLICK_WAIT => {
                if *confirmed {
                    "Hypixel didn't open the menu again in 5 seconds."
                } else {
                    "Hypixel didn't confirm the click in 5 seconds."
                }
            }
            _ => return vec![],
        };
        self.stop_message_privacy(saw, now)
    }

    fn send_for_message_privacy(&mut self, line: &'static str, stage: fn(OwnLine) -> Stage) {
        let id = self.send_queue.push_fixed_first(line);
        if let Some(run) = &mut self.message_privacy.run {
            run.stage = stage(OwnLine { id, sent: None });
        }
    }

    pub(super) fn message_privacy_moved(&mut self, in_limbo: bool, now: Instant) -> Vec<Action> {
        if in_limbo {
            self.message_privacy.returning = None;
        }
        let Some(run) = &self.message_privacy.run else {
            return vec![];
        };
        match &run.stage {
            Stage::Leaving(OwnLine { sent: Some(_), .. }) if !in_limbo => {
                self.send_for_message_privacy("privacy", Stage::Opening);
                vec![]
            }
            // The answer of the registration can name Limbo after a `lobby` went out.
            Stage::Waiting | Stage::Leaving(_) => vec![],
            Stage::Opening(_) | Stage::Reading(_) | Stage::Clicked { .. } if in_limbo => {
                let saw = "Hypixel moved the bridge account back to Limbo.";
                self.stop_message_privacy_at(saw, &RETRY_NOW, Place::InLimbo, now)
            }
            _ => vec![],
        }
    }

    pub(super) fn game_menu_opened(&mut self, menu: &GameMenu, now: Instant) -> Vec<Action> {
        let Some(run) = &mut self.message_privacy.run else {
            return vec![];
        };
        run.open = Some(menu.container);
        let expected = matches!(
            run.stage,
            Stage::Opening(OwnLine { sent: Some(_), .. }) | Stage::Clicked { .. }
        );
        if !expected || menu.title != MENU {
            return vec![];
        }
        let seen = match shown(menu, now) {
            Ok(seen) => seen,
            Err(saw) => {
                return self.stop_message_privacy_at(&saw, &BY_HAND, Place::OnItsWayBack, now);
            }
        };
        run.first.get_or_insert(seen.value);
        run.last = Some(seen.value);
        if let Stage::Clicked { shown, .. } = &mut run.stage {
            *shown = Some(seen);
            return self.click_answered(now);
        }
        self.menu_read(seen, now)
    }

    pub(super) fn message_privacy_set(&mut self, value: &str, now: Instant) -> Vec<Action> {
        let Some(run) = &mut self.message_privacy.run else {
            return vec![];
        };
        let set = format!("Hypixel set {TITLE} to {}", OutsideText::from(value));
        let Stage::Clicked {
            next, confirmed, ..
        } = &mut run.stage
        else {
            return self.stop_message_privacy(&format!("{set} without a click."), now);
        };
        if value != next.name() {
            let saw = format!("{set}, not to {}.", next.name());
            return self.stop_message_privacy(&saw, now);
        }
        *confirmed = true;
        self.click_answered(now)
    }

    fn click_answered(&mut self, now: Instant) -> Vec<Action> {
        let Some(run) = &mut self.message_privacy.run else {
            return vec![];
        };
        let Stage::Clicked {
            next,
            confirmed: true,
            shown,
            ..
        } = &mut run.stage
        else {
            return vec![];
        };
        let Some(shown) = shown.take() else {
            return vec![];
        };
        if shown.value != *next {
            let saw = format!(
                "Hypixel set {TITLE} to {}, but the menu shows {}.",
                next.name(),
                shown.value.name()
            );
            // The text names the last value itself.
            run.last = None;
            return self.stop_message_privacy(&saw, now);
        }
        self.menu_read(shown, now)
    }

    fn menu_read(&mut self, shown: Shown, now: Instant) -> Vec<Action> {
        let Some(run) = &mut self.message_privacy.run else {
            return vec![];
        };
        if shown.value != Privacy::None {
            run.stage = Stage::Reading(shown);
            return vec![];
        }
        let entry = |header| LogEntry::new(Mark::PageBridge, header, YELLOW);
        let (result, entry) = match run.first {
            Some(first) if first != Privacy::None => {
                let (before, after) = (first.name(), shown.value.name());
                let entry = entry("Message privacy changed")
                    .fact("Before", before)
                    .fact("After", after);
                (format!("{TITLE} was {before} and is now {after}."), entry)
            }
            _ => {
                let nothing = "Nothing was clicked.";
                let entry = entry("Message privacy already None").fact("Result", nothing);
                (format!("It was None already. {nothing}"), entry)
            }
        };
        let entry = entry.fact("By", format!("<@{}>", run.admin));
        let reply = Card::titled(TITLE, &result, GREEN);
        self.end_message_privacy(entry, reply, Place::OnItsWayBack, now)
    }

    pub(super) fn game_menu_not_open(&mut self, now: Instant) -> Vec<Action> {
        if (self.message_privacy.run.as_ref())
            .is_some_and(|run| matches!(run.stage, Stage::Clicked { .. }))
        {
            return self.stop_message_privacy(CLOSED, now);
        }
        vec![]
    }

    pub(super) fn message_privacy_disconnected(&mut self, now: Instant) -> Vec<Action> {
        self.message_privacy.returning = None;
        let saw = "The bridge lost the connection to Hypixel.";
        self.stop_message_privacy_at(saw, &RETRY_CONNECTED, Place::Offline, now)
    }

    pub(super) fn message_privacy_stopping(&mut self, now: Instant) -> Vec<Action> {
        if self.message_privacy.run.is_some() {
            // The tick at the end of the stop would send a `limbo` from the lobby.
            self.limbo.disconnected();
        }
        let saw = "The bridge stopped.";
        self.stop_message_privacy_at(saw, &RETRY_CONNECTED, Place::Offline, now)
    }

    fn stop_message_privacy(&mut self, saw: &str, now: Instant) -> Vec<Action> {
        self.stop_message_privacy_at(saw, &RETRY, Place::OnItsWayBack, now)
    }

    fn stop_message_privacy_at(
        &mut self,
        saw: &str,
        next: &Next,
        place: Place,
        now: Instant,
    ) -> Vec<Action> {
        let Some(run) = &self.message_privacy.run else {
            return vec![];
        };
        let last = run.last.map_or(String::new(), |last| {
            format!(" The menu showed {} last.", last.name())
        });
        let reason = format!("{saw}{last}");
        let entry = LogEntry::new(Mark::Error, "Message privacy not set to None", RED)
            .fact("By", format!("<@{}>", run.admin))
            .fact("Reason", &reason)
            .fact("What to do", next.to_do);
        let reply = failure_card(TITLE, &format!("{reason} {}", next.reply));
        self.end_message_privacy(entry, reply, place, now)
    }

    fn end_message_privacy(
        &mut self,
        entry: LogEntry,
        reply: Card,
        place: Place,
        now: Instant,
    ) -> Vec<Action> {
        let Some(run) = self.message_privacy.run.take() else {
            return vec![];
        };
        if let Stage::Leaving(line) | Stage::Opening(line) = &run.stage {
            self.send_queue.remove(line.id);
        }
        let mut actions = Vec::new();
        if place != Place::Offline {
            actions.extend(run.open.map(Action::CloseGameMenu));
        }
        if place == Place::OnItsWayBack {
            self.message_privacy.returning = Some(now);
            // Without a location event for the lobby, none may come for the way back either, and
            // the tries would never end.
            if matches!(run.stage, Stage::Waiting | Stage::Leaving(_)) {
                self.send_to_limbo();
            } else {
                self.return_to_limbo(now);
            }
        }
        let answer = CommandAnswer::on_discord(reply).private();
        actions.extend(self.answer(run.requester, answer));
        actions.push(Action::audit(entry));
        actions
    }
}
