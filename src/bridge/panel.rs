use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::auto_ranks_page::NO_KEY;
use super::commands::{Level, failure_card};
use super::open_panels::OpenPanel;
use super::page_view::PageView;
use super::panel_pages::{Answer, Area, Control, PageOpened, PagePress};
use super::panel_view::{Panel, REOPEN};
use super::setting::{Key, SettingValue};
use super::{
    Action, CommandAnswer, Core, Interaction, PanelResponse, Press, Requester, Response,
    SlashCommand,
};

const NOT_ALLOWED: &str = "Only admins can change settings.";
const OFFICERS_ONLY: &str = "Only officers can use this page.";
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
        let opener = (command.user, level, command.roles);
        self.open_panel(command.interaction, server, opener, area, true, now)
    }

    pub(super) fn panel_level(
        &self,
        manager: bool,
        user: NonZeroU64,
        roles: &[NonZeroU64],
    ) -> Level {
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
        (user, level, roles): (NonZeroU64, Level, Vec<NonZeroU64>),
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
        let opened = self.area_opened(area, user, now);
        let checks = self.check_unknown_keys(user, now);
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
            let opener = (press.user, level, press.roles.clone());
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
            Control::Reset(_) | Control::Move | Control::MessagePrivacy => true,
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
                actions.extend(self.area_opened(*area, press.user, now));
            }
            Control::Recommended(item) => {
                open.show(item.area());
                actions.extend(self.recommended_pressed(*item));
                actions.extend(self.area_opened(item.area(), press.user, now));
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
            | Control::CancelMove
            | Control::CancelMessagePrivacy => {}
            Control::MessagePrivacy => {
                if let Some(refused) = self.message_privacy_refused(&press) {
                    return refused;
                }
            }
            Control::ConfirmMessagePrivacy => return self.start_message_privacy(id, &press, now),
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
                    self.login_replies.pressed.push((requester, now));
                    return actions;
                }
            }
            Control::ConfirmReset(area) => {
                let keys = area.keys();
                let defaults: Vec<_> = (keys.iter())
                    .map(|&key| (key, key.default_value()))
                    .collect();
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
                if !self.settings.lookups() {
                    return private(press.interaction, NO_KEY);
                }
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
                actions.extend(self.change(id, *key, new, &press, now));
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

    fn area_opened(&mut self, area: Area, by: NonZeroU64, now: Instant) -> Vec<Action> {
        (area.page().opened)(self, &PageOpened { by, now })
    }

    pub(super) fn wall_time(&self, now: Instant) -> SystemTime {
        let since_start = self.started.map_or(Duration::ZERO, |start| now - start);
        self.settings.wall_start() + since_start
    }
}
