use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::commands::{Level, failure_card};
use super::lookups::KeyState;
use super::panel_pages::{AREAS, Answer, Area, Click, Control};
use super::panel_view::{Panel, REOPEN};
use super::setting::{Key, SettingValue};
use super::{Action, Core, Interaction, PanelResponse, Response};

// A panel without use for this long closes, before Discord's 15-minute interaction token
// expires.
const IDLE: Duration = Duration::from_secs(600);
const HISTORY: usize = 5;
// A page whose readout moves with each chat line, such as Members, would otherwise edit the
// panel at the pace of the chat, and Discord rate-limits the edits.
const EDIT_GAP: Duration = Duration::from_secs(2);
const NOT_ALLOWED: &str = "Only admins can change settings.";
const OFFICERS_ONLY: &str = "Only officers can use this page.";
const OTHER_SERVER: &str =
    "This bridge belongs to another Discord server. Change its settings there.";

// A /config command, or a click or form in a settings panel.
#[derive(Debug, PartialEq)]
pub struct PanelInput {
    pub interaction: Interaction,
    pub kind: InputKind,
    pub control: String,
    // The picked channels, roles, or option, or the text of a form.
    pub values: Vec<String>,
    pub user: NonZeroU64,
    // The member's name as the server shows it, for a guild notification notice.
    pub name: String,
    // The URL of the member's avatar, for the picture of an audit entry.
    pub avatar: String,
    pub roles: Vec<NonZeroU64>,
    // Discord's Manage Server permission, which opens /config before any role is set.
    pub manager: bool,
    // The Discord server where the member used the panel.
    pub server: NonZeroU64,
}

// The kind of Discord interaction that brought a panel input, which its trace shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputKind {
    // /config.
    Command,
    // A button or a menu.
    Control,
    Form,
}

// A setting changed on Discord. None is the default.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub at: SystemTime,
    pub member: NonZeroU64,
    pub setting: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

struct OpenPanel {
    // The latest interaction, whose token can still edit the panel when it closes.
    interaction: Interaction,
    used: Instant,
    area: Area,
    // The level of the member who opened it, which decides the pages that it shows.
    level: Level,
    changes: Vec<String>,
    // Reset to defaults was pressed, and the page asks before it resets.
    asks_reset: bool,
    // Move to another server was pressed, and the page asks before it moves.
    asks_move: bool,
    // The view that the member sees, from the last answer or edit.
    shown: Panel,
    // The last edit, which an answer to a press does not count as.
    edited: Option<Instant>,
}

#[derive(Default)]
pub struct Panels {
    open: HashMap<NonZeroU64, OpenPanel>,
    // Newest first.
    pub(super) history: Vec<Change>,
}

impl Panels {
    pub fn new(mut history: Vec<Change>) -> Self {
        history.truncate(HISTORY);
        Self {
            history,
            ..Self::default()
        }
    }

    pub(super) fn asks_reset(&self, panel: NonZeroU64) -> bool {
        self.open.get(&panel).is_some_and(|open| open.asks_reset)
    }

    pub(super) fn asks_move(&self, panel: NonZeroU64) -> bool {
        self.open.get(&panel).is_some_and(|open| open.asks_move)
    }

    // A change made on the panel, with its line for the closed panel's summary.
    pub(super) fn record(&mut self, panel: NonZeroU64, summary: String, change: Change) {
        if let Some(open) = self.open.get_mut(&panel) {
            open.changes.push(summary);
        }
        self.history.insert(0, change);
        self.history.truncate(HISTORY);
    }
}

fn refusal(level: Level) -> &'static str {
    if level == Level::Admin {
        NOT_ALLOWED
    } else {
        OFFICERS_ONLY
    }
}

fn private(interaction: Interaction, text: &str) -> Vec<Action> {
    vec![Action::Respond {
        interaction,
        response: Response::PrivateCard(failure_card("Settings", text)),
    }]
}

impl Core {
    pub(super) fn panel_input(&mut self, input: PanelInput, now: Instant) -> Vec<Action> {
        if self.is_other_server(input.server) {
            return private(input.interaction, OTHER_SERVER);
        }
        let level = if input.manager {
            Level::Admin
        } else {
            self.level_of(&input.roles)
        };
        let id = input.interaction.id;
        // /config posts a new panel, and Open again turns the closed panel into one.
        let opens = match input.control.strip_prefix("open:") {
            Some(area) => Some((Area::from_name(area), true)),
            None if input.control == REOPEN => Some((Area::Overview, false)),
            None => None,
        };
        if let Some((area, new_message)) = opens {
            if level < area.page().level {
                return private(input.interaction, refusal(area.page().level));
            }
            let pinned = self.pin_server(input.server, now);
            let opened = self.area_opened(id, area, now);
            // A key that failed to answer before gets another check when someone looks.
            let mut checks = Vec::new();
            if self.settings.lookups() && self.lookups.key == KeyState::Unknown {
                let outcomes = self.lookups.check_key();
                checks = self.hypixel_outcomes(outcomes, now);
            }
            let panel = self.panel_view(id, area, level);
            self.panels.open.insert(
                id,
                OpenPanel {
                    interaction: input.interaction.clone(),
                    used: now,
                    area,
                    level,
                    changes: Vec::new(),
                    asks_reset: false,
                    asks_move: false,
                    shown: panel.clone(),
                    edited: None,
                },
            );
            let response = if new_message {
                PanelResponse::Open(panel)
            } else {
                PanelResponse::Update(panel)
            };
            let mut actions = vec![Action::PanelRespond {
                interaction: input.interaction,
                response,
            }];
            actions.extend(checks);
            actions.extend(opened);
            actions.extend(pinned);
            return actions;
        }
        let lost = |interaction| {
            vec![Action::PanelRespond {
                interaction,
                response: PanelResponse::Update(super::panel_view::closed(&[])),
            }]
        };
        // A panel from an older build can hold a control whose setting or page has another
        // name now.
        let Some((id, control)) = Control::parse(&input.control) else {
            return lost(input.interaction);
        };
        if level < control.level() {
            return private(input.interaction, refusal(control.level()));
        }
        // After a restart, the old panel's controls lead nowhere.
        let Some(open) = self.panels.open.get_mut(&id) else {
            return lost(input.interaction);
        };
        let mut actions = Vec::new();
        match &control {
            Control::Area(area) => {
                open.area = *area;
                actions.extend(self.area_opened(id, *area, now));
            }
            Control::Page(area, action) => {
                let click = Click {
                    panel: id,
                    action,
                    input: &input,
                    now,
                };
                match (area.page().control)(self, &click) {
                    Answer::Redraw(more) => actions.extend(more),
                    Answer::Form(form) => {
                        return vec![Action::PanelRespond {
                            interaction: input.interaction,
                            response: form,
                        }];
                    }
                    Answer::Refusal(text) => return private(input.interaction, &text),
                    Answer::Reply(actions) => return actions,
                }
            }
            Control::Form(key) => {
                if let Some(form) = self.form(id, *key) {
                    return vec![Action::PanelRespond {
                        interaction: input.interaction,
                        response: form,
                    }];
                }
            }
            Control::Reset(_) | Control::CancelReset(_) | Control::Move | Control::CancelMove => {}
            Control::ConfirmMove => {
                if let Some(actions) = self.move_server(id, &input, now) {
                    return actions;
                }
            }
            Control::CheckAgain(area) => {
                let lacked = match area {
                    Area::Members => self.card_lacks(id),
                    _ => self.lacked_in_game(*area),
                };
                actions.extend(self.check_again(lacked, now));
            }
            Control::Login => {
                if let Some(card) = self.login_reply() {
                    return vec![Action::Respond {
                        interaction: input.interaction,
                        response: Response::PrivateCard(card),
                    }];
                }
            }
            Control::ConfirmReset(area) => {
                for key in area.keys() {
                    actions.extend(self.change(id, key, key.default_value(), &input, now));
                }
            }
            Control::Rank(rank) => {
                let mut ranks = self.settings.rank_roles().to_vec();
                ranks.retain(|(name, _)| name != rank);
                if let Some(role) = input.values.first().and_then(|id| id.parse().ok()) {
                    ranks.push((self.guild_ranks().spelling(rank), role));
                }
                let new = SettingValue::Ranks(ranks);
                actions.extend(self.change(id, Key::RankRoles, new, &input, now));
            }
            Control::Set(key) | Control::Toggle(key) | Control::Text(key) => {
                let new = match self.new_value(&control, *key, &input.values) {
                    Ok(new) => new,
                    Err(problem) => return private(input.interaction, &problem),
                };
                actions.extend(self.change(id, *key, new, &input, now));
            }
        }
        // Only a token whose answer updated the panel can edit it later. A form's modal and a
        // private reply cannot.
        let (area, level) = match self.panels.open.get_mut(&id) {
            // The idle time counts from the token that closes the panel.
            Some(open) => {
                open.interaction = input.interaction.clone();
                open.used = now;
                open.asks_reset = matches!(control, Control::Reset(_));
                open.asks_move = control == Control::Move;
                (open.area, open.level)
            }
            None => (Area::Overview, level),
        };
        let panel = self.panel_view(id, area, level);
        if let Some(open) = self.panels.open.get_mut(&id) {
            open.shown = panel.clone();
        }
        actions.insert(
            0,
            Action::PanelRespond {
                interaction: input.interaction,
                response: PanelResponse::Update(panel),
            },
        );
        actions
    }

    fn area_opened(&mut self, panel: NonZeroU64, area: Area, now: Instant) -> Vec<Action> {
        (area.page().opened)(self, panel, now)
    }

    pub(super) fn wall_time(&self, now: Instant) -> SystemTime {
        let since_start = self.started.map_or(Duration::ZERO, |start| now - start);
        self.settings.wall_start() + since_start
    }

    pub(super) fn close_idle_panels(&mut self, now: Instant) -> Vec<Action> {
        self.close_panels(|open| now.duration_since(open.used) >= IDLE)
    }

    pub(super) fn close_all_panels(&mut self) -> Vec<Action> {
        self.close_panels(|_| true)
    }

    // The panel closes with its answer to this interaction.
    pub(super) fn close_panel(&mut self, panel: NonZeroU64, interaction: Interaction) -> Action {
        for area in AREAS {
            (area.page().closed)(self, panel);
        }
        let open = self.panels.open.remove(&panel);
        let changes = open.map(|open| open.changes).unwrap_or_default();
        Action::PanelRespond {
            interaction,
            response: PanelResponse::Update(super::panel_view::closed(&changes)),
        }
    }

    fn close_panels(&mut self, closes: impl Fn(&OpenPanel) -> bool) -> Vec<Action> {
        let closing: Vec<NonZeroU64> = self
            .panels
            .open
            .iter()
            .filter(|(_, open)| closes(open))
            .map(|(&id, _)| id)
            .collect();
        closing
            .into_iter()
            .filter_map(|id| {
                for area in AREAS {
                    (area.page().closed)(self, id);
                }
                self.panels.open.remove(&id)
            })
            .map(|open| Action::EditPanel {
                interaction: open.interaction,
                panel: super::panel_view::closed(&open.changes),
            })
            .collect()
    }

    // A page's view depends only on the core's state, so a panel whose view changed shows news,
    // such as a checked API key, without a click.
    pub(super) fn redraw_changed_panels(&mut self, now: Instant) -> Vec<Action> {
        let due: Vec<(NonZeroU64, Panel)> = self
            .panels
            .open
            .iter()
            .filter(|(_, open)| open.edited.is_none_or(|at| now - at >= EDIT_GAP))
            .map(|(&id, open)| (id, self.panel_view(id, open.area, open.level)))
            .collect();
        let mut actions = Vec::new();
        for (id, panel) in due {
            let Some(open) = self.panels.open.get_mut(&id) else {
                continue;
            };
            if open.shown != panel {
                open.shown = panel.clone();
                open.edited = Some(now);
                actions.push(Action::EditPanel {
                    interaction: open.interaction.clone(),
                    panel,
                });
            }
        }
        actions
    }

    pub(super) fn panel_shows(&self, area: Area) -> bool {
        self.panels.open.values().any(|open| open.area == area)
    }
}
