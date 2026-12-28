use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::commands::{Level, failure_card};
use super::lookups::KeyState;
use super::page_view::{PageView, View};
use super::panel_pages::{AREAS, Answer, Area, Control, PagePress};
use super::panel_view::{Panel, REOPEN};
use super::setting::{Key, SettingValue};
use super::{
    Action, CommandAnswer, Core, Interaction, PanelResponse, Press, Requester, Response,
    SlashCommand,
};

// A panel without use for this long closes, before Discord's 15-minute interaction token
// expires.
const IDLE: Duration = Duration::from_secs(600);
const HISTORY: usize = 5;
// A page whose readout moves with each chat line, such as Members, would otherwise queue an edit
// for each line. Each edit replaces the one before, and the queue also carries the answers to
// presses, so the edits in between merge into one.
const EDIT_GAP: Duration = Duration::from_secs(2);
const NOT_ALLOWED: &str = "Only admins can change settings.";
const OFFICERS_ONLY: &str = "Only officers can use this page.";
const SAME_PREFIXES: &str =
    "The Soopy prefix and the command prefix can't be the same. Change one of them first.";
const RESET_SAME_PREFIXES: &str = "A reset would make the Soopy prefix and the command prefix the same. Change the other settings one by one.";
const OTHER_SERVER: &str =
    "This bridge belongs to another Discord server. Change its settings there.";

// The slash command that opens a panel.
pub const CONFIG: &str = "config";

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
    // The roles of the member at the last press, for a page that a command permission opens.
    roles: Vec<NonZeroU64>,
    changes: Vec<String>,
    // The pressed control that the page asks about first: Reset to defaults, Move to another
    // server, or a switch that cancels competitions.
    asks: Option<Control>,
    // The view state of the page that the panel shows.
    view: PageView,
    // The view that the member sees, from the last answer or edit.
    shown: Panel,
    // The last edit, which an answer to a press does not count as.
    edited: Option<Instant>,
}

impl OpenPanel {
    fn show(&mut self, area: Area) {
        self.area = area;
        self.view = PageView::fresh(area);
    }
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

    pub(super) fn asks(&self, panel: NonZeroU64) -> Option<&Control> {
        self.open.get(&panel)?.asks.as_ref()
    }

    // The view state of the page, while the panel shows it.
    pub(super) fn view<V: View>(&self, panel: NonZeroU64) -> Option<&V> {
        V::of(&self.open.get(&panel)?.view)
    }

    pub(super) fn view_mut<V: View>(&mut self, panel: NonZeroU64) -> Option<&mut V> {
        V::of_mut(&mut self.open.get_mut(&panel)?.view)
    }

    // The view state of the page in each panel that shows it.
    pub(super) fn views<V: View>(&self) -> impl Iterator<Item = &V> {
        self.open.values().filter_map(|open| V::of(&open.view))
    }

    pub(super) fn views_mut<V: View>(&mut self) -> impl Iterator<Item = &mut V> {
        self.open
            .values_mut()
            .filter_map(|open| V::of_mut(&mut open.view))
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

fn page_refusal(area: Area) -> String {
    let page = area.page();
    match page.command {
        Some(command) => format!(
            "Only admins and roles with /{} can use this page.",
            command.name
        ),
        None => refusal(page.level).into(),
    }
}

fn private(interaction: Interaction, text: &str) -> Vec<Action> {
    vec![Action::Respond {
        interaction,
        response: Response::PrivateCard(failure_card("Settings", text)),
    }]
}

// Every control and form of a panel has an ID with this start.
pub(super) fn is_panel_control(control: &str) -> bool {
    control.starts_with("cfg:")
}

impl Core {
    pub(super) fn config_command(&mut self, command: SlashCommand, now: Instant) -> Vec<Action> {
        // A panel belongs to a Discord server.
        let Some(server) = command.server else {
            return vec![];
        };
        if self.is_other_server(server) && !self.another_server_can_take_over() {
            return private(command.interaction, OTHER_SERVER);
        }
        let level = self.panel_level(command.manager, command.user, &command.roles);
        let area = command
            .arguments
            .first()
            .map_or(Area::Overview, |area| Area::from_name(area));
        let opener = (level, command.roles);
        self.open_panel(command.interaction, server, opener, area, true, now)
    }

    fn panel_level(&self, manager: bool, user: NonZeroU64, roles: &[NonZeroU64]) -> Level {
        if manager {
            Level::Admin
        } else {
            self.level_of(user, roles)
        }
    }

    pub(super) fn opens(&self, area: Area, level: Level, roles: &[NonZeroU64]) -> bool {
        level >= area.page().level
            || (area.page().command)
                .is_some_and(|command| roles.iter().any(|&role| self.allows(role, command)))
    }

    pub(super) fn panel_roles(&self, panel: NonZeroU64) -> &[NonZeroU64] {
        self.panels
            .open
            .get(&panel)
            .map_or(&[], |open| open.roles.as_slice())
    }

    // /config posts a new panel, and Open again turns the closed panel into one.
    fn open_panel(
        &mut self,
        interaction: Interaction,
        server: NonZeroU64,
        (level, roles): (Level, Vec<NonZeroU64>),
        area: Area,
        new_message: bool,
        now: Instant,
    ) -> Vec<Action> {
        if !self.opens(area, level, &roles) {
            return private(interaction, &page_refusal(area));
        }
        if let Some(why) = self.page_closed(area) {
            return private(interaction, &format!("{why}."));
        }
        let forgot = self.take_over_from_left_server(server, now);
        let id = interaction.id;
        // The first draw reads the view state and the roles by the panel's ID, which an older
        // panel can share.
        self.panels.open.insert(
            id,
            OpenPanel {
                interaction: interaction.clone(),
                used: now,
                area,
                level,
                roles,
                changes: Vec::new(),
                asks: None,
                view: PageView::fresh(area),
                shown: Panel {
                    color: 0,
                    blocks: Vec::new(),
                },
                edited: None,
            },
        );
        let pinned = self.pin_server(server, now);
        let opened = self.area_opened(id, area, now);
        // A key that failed to answer before gets another check when someone looks.
        let mut checks = Vec::new();
        if self.settings.lookups() && self.lookups.key == KeyState::Unknown {
            let outcomes = self.lookups.check_key();
            checks = self.hypixel_outcomes(outcomes, now);
        }
        let panel = self.panel_view(id, area, level);
        if let Some(open) = self.panels.open.get_mut(&id) {
            open.shown = panel.clone();
        }
        let response = if new_message {
            PanelResponse::Open(panel)
        } else {
            PanelResponse::Update(panel)
        };
        let mut actions = vec![Action::PanelRespond {
            interaction,
            response,
        }];
        actions.extend(checks);
        actions.extend(opened);
        actions.extend(forgot);
        actions.extend(pinned);
        actions
    }

    pub(super) fn panel_press(
        &mut self,
        press: Press,
        server: NonZeroU64,
        now: Instant,
    ) -> Vec<Action> {
        if self.is_other_server(server) && !self.another_server_can_take_over() {
            return private(press.interaction, OTHER_SERVER);
        }
        let level = self.panel_level(press.manager, press.user, &press.roles);
        if press.control == REOPEN {
            let opener = (level, press.roles.clone());
            return self.open_panel(
                press.interaction,
                server,
                opener,
                Area::Overview,
                false,
                now,
            );
        }
        let lost = |interaction| {
            vec![Action::PanelRespond {
                interaction,
                response: PanelResponse::Update(super::panel_view::closed(&[])),
            }]
        };
        // A panel from an older build can hold a control whose setting or page has another
        // name now.
        let Some((id, control)) = Control::parse(&press.control) else {
            return lost(press.interaction);
        };
        let refused = match &control {
            Control::Area(area) | Control::Page(area, _) | Control::CheckAgain(area) => {
                (!self.opens(*area, level, &press.roles)).then(|| page_refusal(*area))
            }
            _ => (level < control.level()).then(|| refusal(control.level()).into()),
        };
        if let Some(text) = refused {
            return private(press.interaction, &text);
        }
        if let Control::Area(area) = control
            && let Some(why) = self.page_closed(area)
        {
            return private(press.interaction, &format!("{why}."));
        }
        let asks = match &control {
            Control::Reset(_) | Control::Move => true,
            Control::Toggle(key) => self.cancelled_by_turning_off(*key).is_some(),
            _ => false,
        };
        // After a restart, the old panel's controls lead nowhere.
        let Some(open) = self.panels.open.get_mut(&id) else {
            return lost(press.interaction);
        };
        open.roles = press.roles.clone();
        let mut actions = Vec::new();
        match &control {
            Control::Area(area) => {
                open.show(*area);
                actions.extend(self.area_opened(id, *area, now));
            }
            Control::Recommended(item) => {
                open.show(item.area());
                actions.extend(self.recommended_pressed(*item));
                actions.extend(self.area_opened(id, item.area(), now));
            }
            Control::Page(area, action) => {
                let pressed = PagePress {
                    panel: id,
                    action,
                    press: &press,
                    now,
                };
                match (area.page().control)(self, &pressed) {
                    Answer::Redraw(more) => actions.extend(more),
                    Answer::Form(form) => {
                        return vec![Action::PanelRespond {
                            interaction: press.interaction,
                            response: form,
                        }];
                    }
                    Answer::Refusal(text) => return private(press.interaction, &text),
                    Answer::Reply(actions) => return actions,
                }
            }
            Control::Form(key) => {
                if let Some(form) = self.form(id, *key) {
                    return vec![Action::PanelRespond {
                        interaction: press.interaction,
                        response: form,
                    }];
                }
            }
            Control::Toggle(_) if asks => {}
            Control::Reset(_)
            | Control::CancelQuestion(_)
            | Control::Move
            | Control::CancelMove => {}
            Control::ConfirmMove => {
                if let Some(actions) = self.move_server(id, &press, now) {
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
                    let requester = Requester::press(press.interaction);
                    let answer = CommandAnswer::on_discord(card).private();
                    let (actions, requester) = self.answer_kept(requester, answer);
                    self.login_replies.push((requester, now));
                    return actions;
                }
            }
            Control::ConfirmReset(area) => {
                let keys = area.keys();
                let defaults: Vec<_> = (keys.iter())
                    .map(|&key| (key, key.default_value()))
                    .collect();
                if self.makes_same_prefixes(&defaults) {
                    return private(press.interaction, RESET_SAME_PREFIXES);
                }
                for (key, default) in defaults {
                    actions.extend(self.change(id, key, default, &press, now));
                }
                actions.extend(self.recommended_reset(&keys));
            }
            Control::Rank(rank) => {
                let mut ranks = self.settings.rank_roles().to_vec();
                ranks.retain(|(name, _)| name != rank);
                if let Some(role) = press.values.first().and_then(|id| id.parse().ok()) {
                    ranks.push((self.guild_ranks().spelling(rank), role));
                }
                let new = SettingValue::Ranks(ranks);
                actions.extend(self.change(id, Key::RankRoles, new, &press, now));
            }
            Control::Toggle(Key::SyncNicknames) if self.nickname_preview_wanted() => {
                actions.extend(self.preview_nicknames(id));
            }
            Control::Toggle(Key::DemoteLostPlace) if self.demotion_preview_wanted() => {
                self.preview_demotions(id, now);
            }
            Control::Set(key)
            | Control::Toggle(key)
            | Control::ConfirmOff(key)
            | Control::Text(key) => {
                let new = match self.new_value(&control, *key, &press.values) {
                    Ok(new) => new,
                    Err(problem) => return private(press.interaction, &problem),
                };
                let change = [(*key, new)];
                if self.makes_same_prefixes(&change) {
                    return private(press.interaction, SAME_PREFIXES);
                }
                let [(key, new)] = change;
                actions.extend(self.change(id, key, new, &press, now));
            }
        }
        // Only a token whose answer updated the panel can edit it later. A form's modal and a
        // private reply cannot.
        let (area, level) = match self.panels.open.get_mut(&id) {
            // The idle time counts from the token that closes the panel.
            Some(open) => {
                open.interaction = press.interaction.clone();
                open.used = now;
                open.asks = asks.then_some(control);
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
                interaction: press.interaction,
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
    // such as a checked API key, without a pressed.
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
}
