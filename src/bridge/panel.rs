use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::cards::YELLOW;
use super::commands::{Level, failure_card};
use super::guild_data::GuildDataAnnouncement;
use super::lookups::KeyState;
use super::panel_pages::{AREAS, Answer, Area, Click, Control};
use super::panel_view::REOPEN;
use super::rank_picker::same_rank;
use super::setting::{Key, SettingValue};
use super::{Action, Card, Core, Interaction, PanelResponse, Response};
use crate::config::Source;

// A panel without use for this long closes, before Discord's 15-minute interaction token
// expires.
const IDLE: Duration = Duration::from_secs(600);
const HISTORY: usize = 5;
const NOT_ALLOWED: &str = "Only admins can change settings.";
const OFFICERS_ONLY: &str = "Only officers can use this page.";
const OTHER_SERVER: &str =
    "This bridge belongs to another Discord server. Change its settings there.";

// A /config command, or a click or form in a settings panel.
#[derive(Debug, PartialEq)]
pub struct PanelInput {
    pub interaction: Interaction,
    pub control: String,
    // The picked channels, roles, or option, or the text of a form.
    pub values: Vec<String>,
    pub user: NonZeroU64,
    // The member's name as the server shows it, for a guild notification notice.
    pub name: String,
    pub roles: Vec<NonZeroU64>,
    // Discord's Manage Server permission, which opens /config before any role is set.
    pub manager: bool,
}

// What the bot may do on the Discord server, for the panel's warnings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BotAccess {
    pub manage_roles: bool,
    pub manage_nicknames: bool,
    pub top_role: i64,
    pub role_positions: HashMap<NonZeroU64, i64>,
    // Whether the bot can view and post in each channel.
    pub channels: HashMap<NonZeroU64, bool>,
    // The channels of the bot's other servers.
    pub elsewhere: HashSet<NonZeroU64>,
    pub avatar: Option<String>,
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
    // The latest interaction's token, which can still edit the panel when it closes.
    token: String,
    used: Instant,
    area: Area,
    // The level of the member who opened it, which decides the pages that it shows.
    level: Level,
    changes: Vec<String>,
    // Reset to defaults was pressed, and the page asks before it resets.
    asks_reset: bool,
}

#[derive(Default)]
pub struct Panels {
    open: HashMap<NonZeroU64, OpenPanel>,
    pub(super) access: Option<BotAccess>,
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
        if self.other_server() {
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
            let opened = self.area_opened(id, area, now);
            // A key that failed to answer before gets another check when someone looks.
            let mut checks = Vec::new();
            if self.settings.lookups() && self.lookups.key == KeyState::Unknown {
                let outcomes = self.lookups.check_key();
                checks = self.lookup_outcomes(outcomes, now);
            }
            self.panels.open.insert(
                id,
                OpenPanel {
                    token: input.interaction.token.clone(),
                    used: now,
                    area,
                    level,
                    changes: Vec::new(),
                    asks_reset: false,
                },
            );
            let panel = self.panel_view(id, area, level);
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
            return actions;
        }
        let Some((id, control)) = Control::parse(&input.control) else {
            return vec![];
        };
        if level < control.level() {
            return private(input.interaction, refusal(control.level()));
        }
        // After a restart, the old panel's controls lead nowhere.
        let Some(open) = self.panels.open.get_mut(&id) else {
            return vec![Action::PanelRespond {
                interaction: input.interaction,
                response: PanelResponse::Update(super::panel_view::closed(&[])),
            }];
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
            Control::Reset(_) | Control::CancelReset(_) => {}
            Control::ConfirmReset(area) => {
                for key in area.keys() {
                    actions.extend(self.change(id, key, key.default_value(), input.user, now));
                }
            }
            Control::Rank(rank) => {
                let mut ranks = self.settings.rank_roles().to_vec();
                ranks.retain(|(name, _)| !same_rank(name, rank));
                if let Some(role) = input.values.first().and_then(|id| id.parse().ok()) {
                    ranks.push((self.guild_spelling(rank), role));
                }
                let new = SettingValue::Ranks(ranks);
                actions.extend(self.change(id, Key::RankRoles, new, input.user, now));
            }
            Control::Set(key) | Control::Toggle(key) | Control::Text(key) => {
                let new = match self.new_value(&control, *key, &input.values) {
                    Ok(new) => new,
                    Err(problem) => return private(input.interaction, &problem),
                };
                actions.extend(self.change(id, *key, new, input.user, now));
            }
        }
        // Only a token whose answer updated the panel can edit it later. A form's modal and a
        // private reply cannot.
        let (area, level) = match self.panels.open.get_mut(&id) {
            // The idle time counts from the token that closes the panel.
            Some(open) => {
                open.token = input.interaction.token.clone();
                open.used = now;
                open.asks_reset = matches!(control, Control::Reset(_));
                (open.area, open.level)
            }
            None => (Area::Overview, level),
        };
        let panel = self.panel_view(id, area, level);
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

    pub(super) fn change(
        &mut self,
        panel: NonZeroU64,
        key: Key,
        new: SettingValue,
        member: NonZeroU64,
        now: Instant,
    ) -> Vec<Action> {
        if self.settings.locked(key).is_some() {
            return vec![];
        }
        let old = self.settings.get(key);
        if old == new {
            return vec![];
        }
        let managed_before: Vec<NonZeroU64> = self.settings.managed_roles().collect();
        let (summary, audit) = change_texts(key, member, &old, &new);
        let (old_text, new_text) = (key.stored(&old), key.stored(&new));
        self.settings.set(key, new);
        if let Some(open) = self.panels.open.get_mut(&panel) {
            open.changes.push(summary);
        }
        let change = Change {
            at: self.wall_time(now),
            member,
            setting: key.name().into(),
            old: old_text,
            new: new_text.clone(),
        };
        self.panels.history.insert(0, change.clone());
        self.panels.history.truncate(HISTORY);
        let source = if new_text.is_some() {
            Source::Discord
        } else {
            Source::Default
        };
        self.settings.set_source(key, source);
        let mut actions = vec![Action::SaveSetting(change)];
        actions.push(settings_audit(audit));
        if key == Key::LogChannel && self.settings.log_channel().is_some() {
            actions.push(Action::alert(self.status_card()));
        }
        if key == Key::WaitlistChannel {
            actions.extend(self.waitlist_moved(now));
            self.read_slots(now);
        }
        if key.role_sync() {
            let dropped: Vec<NonZeroU64> = managed_before
                .into_iter()
                .filter(|role| !self.settings.managed_roles().any(|now| now == *role))
                .collect();
            actions.extend(self.resync_all(&dropped));
        }
        actions
    }

    pub(super) fn wall_time(&self, now: Instant) -> SystemTime {
        let since_start = self.started.map_or(Duration::ZERO, |start| now - start);
        self.settings.wall_start() + since_start
    }

    pub(super) fn close_idle_panels(&mut self, now: Instant) -> Vec<Action> {
        let idle: Vec<NonZeroU64> = self
            .panels
            .open
            .iter()
            .filter(|(_, open)| now.duration_since(open.used) >= IDLE)
            .map(|(&id, _)| id)
            .collect();
        idle.into_iter()
            .filter_map(|id| {
                for area in AREAS {
                    (area.page().closed)(self, id);
                }
                self.panels.open.remove(&id)
            })
            .map(|open| Action::EditPanel {
                token: open.token,
                panel: super::panel_view::closed(&open.changes),
            })
            .collect()
    }

    // An open Rank roles page shows the ranks once the member list arrives.
    pub(super) fn show_ranks(&self) -> Vec<Action> {
        self.redraw_panels(|area| area == Area::RankRoles)
    }

    // The pages that show the guild data draw each read.
    pub(super) fn guild_data_announced(&self, announcement: GuildDataAnnouncement) -> Vec<Action> {
        match announcement {
            GuildDataAnnouncement::Read => self.redraw_panels(|area| {
                matches!(area, Area::Members | Area::Purge | Area::AutoRanks)
            }),
        }
    }

    pub(super) fn panel_shows(&self, area: Area) -> bool {
        self.panels.open.values().any(|open| open.area == area)
    }

    // Open panels show news, such as a checked API key, without a click.
    pub(super) fn redraw_panels(&self, shows: impl Fn(Area) -> bool) -> Vec<Action> {
        self.panels
            .open
            .iter()
            .filter(|(_, open)| shows(open.area))
            .map(|(&id, open)| Action::EditPanel {
                token: open.token.clone(),
                panel: self.panel_view(id, open.area, open.level),
            })
            .collect()
    }

    // The bot can be in more servers than the bridge's, and Manage Server in any of them would
    // open the panel. A deleted guild channel is in no server, so the bridge's own server can
    // still pick a new one. Before the setup, any server can.
    fn other_server(&self) -> bool {
        match (self.settings.guild_channel(), &self.panels.access) {
            (Some(guild), Some(access)) => access.elsewhere.contains(&guild),
            _ => false,
        }
    }

    pub(super) fn bot_access(&mut self, access: BotAccess) -> Vec<Action> {
        self.panels.access = Some(access);
        vec![]
    }
}

// The line for the closed panel's summary, and the audit entry.
fn change_texts(
    key: Key,
    member: NonZeroU64,
    old: &SettingValue,
    new: &SettingValue,
) -> (String, String) {
    if let (SettingValue::Words(before), SettingValue::Words(after)) = (old, new) {
        let added = after.iter().filter(|word| !before.contains(word)).count();
        let removed = before.iter().filter(|word| !after.contains(word)).count();
        let changed = format!(
            "<@{member}> changed the {}: {added} added, {removed} removed",
            key.label()
        );
        return (changed.clone(), format!("{changed}."));
    }
    let (old, new) = (old.describe(), new.describe());
    (
        format!("<@{member}> changed the {}: {old} → {new}", key.label()),
        format!(
            "<@{member}> changed the {} from {old} to {new}.",
            key.label()
        ),
    )
}

// The audit entry of an admin's change on the panel.
pub(super) fn settings_audit(text: String) -> Action {
    Action::audit(Card::titled("Settings", &text, YELLOW))
}
