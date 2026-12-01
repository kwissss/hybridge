use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::commands::{Level, failure_embed};
use super::embeds::{Embed, YELLOW};
use super::lookups::KeyState;
use super::setting::{self, Key, SettingValue};
use super::{Action, Core, Interaction, LinkEncoder, PanelResponse, Response};
use crate::config::Source;

// A panel without use for this long closes, before Discord's 15-minute interaction token
// expires.
const IDLE: Duration = Duration::from_secs(600);
const HISTORY: usize = 5;
const NOT_ALLOWED: &str = "Only admins can change settings.";
const OTHER_SERVER: &str =
    "This bridge belongs to another Discord server, so its settings cannot change here.";

// A /config command, or a click or form in a settings panel.
#[derive(Debug, PartialEq)]
pub struct PanelInput {
    pub interaction: Interaction,
    pub control: String,
    // The picked channels, roles, or option, or the text of a form.
    pub values: Vec<String>,
    pub user: NonZeroU64,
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Area {
    Overview,
    Channels,
    Access,
    Roles,
    Relay,
    Notifications,
    Hypixel,
}

impl Area {
    pub fn name(self) -> &'static str {
        match self {
            Area::Overview => "overview",
            Area::Channels => "channels",
            Area::Access => "access",
            Area::Roles => "roles",
            Area::Relay => "relay",
            Area::Notifications => "notifications",
            Area::Hypixel => "hypixel",
        }
    }

    fn from_name(name: &str) -> Area {
        [
            Area::Channels,
            Area::Access,
            Area::Roles,
            Area::Relay,
            Area::Notifications,
            Area::Hypixel,
        ]
        .into_iter()
        .find(|area| area.name() == name)
        .unwrap_or(Area::Overview)
    }

    pub fn keys(self) -> &'static [Key] {
        match self {
            Area::Channels => &[
                Key::GuildChannel,
                Key::OfficerChannel,
                Key::LogChannel,
                Key::NotificationChannel,
            ],
            Area::Access => &[Key::OfficerRoles, Key::AdminRoles],
            Area::Roles => &[
                Key::VerifiedRole,
                Key::GuildMemberRole,
                Key::RankRoles,
                Key::SyncNicknames,
                Key::AutoLink,
            ],
            Area::Relay => &[Key::Prefix, Key::LinkEncoder, Key::FilteredWords],
            Area::Notifications => &[Key::Notifications],
            Area::Overview | Area::Hypixel => &[],
        }
    }
}

// A control of a settings panel. Discord sends it back as cfg:{panel}:{verb}:{argument}.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Control {
    Area(Area),
    Reset(Area),
    Form(Key),
    Text(Key),
    Set(Key),
    Toggle(Key),
    Rank(String),
}

impl Control {
    pub(super) fn id(&self, panel: NonZeroU64) -> String {
        let (verb, argument) = match self {
            Control::Area(area) => ("area", area.name()),
            Control::Reset(area) => ("reset", area.name()),
            Control::Form(key) => ("form", key.name()),
            Control::Text(key) => ("text", key.name()),
            Control::Set(key) => ("set", key.name()),
            Control::Toggle(key) => ("toggle", key.name()),
            Control::Rank(rank) => ("rank", rank.as_str()),
        };
        format!("cfg:{panel}:{verb}:{argument}")
    }

    fn parse(id: &str) -> Option<(NonZeroU64, Control)> {
        let (panel, rest) = id.strip_prefix("cfg:")?.split_once(':')?;
        let (verb, argument) = rest.split_once(':')?;
        let key = || Key::from_name(argument);
        let control = match verb {
            "area" => Control::Area(Area::from_name(argument)),
            "reset" => Control::Reset(Area::from_name(argument)),
            "form" => Control::Form(key()?),
            "text" => Control::Text(key()?),
            "set" => Control::Set(key()?),
            "toggle" => Control::Toggle(key()?),
            "rank" => Control::Rank(argument.into()),
            _ => return None,
        };
        Some((panel.parse().ok()?, control))
    }
}

struct OpenPanel {
    // The latest interaction's token, which can still edit the panel when it closes.
    token: String,
    used: Instant,
    area: Area,
    changes: Vec<String>,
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
}

fn private(interaction: Interaction, text: &str) -> Vec<Action> {
    vec![Action::Respond {
        interaction,
        response: Response::Embed {
            embed: failure_embed("Settings", text),
            ephemeral: true,
        },
    }]
}

impl Core {
    pub(super) fn panel_input(&mut self, input: PanelInput, now: Instant) -> Vec<Action> {
        if self.other_server() {
            return private(input.interaction, OTHER_SERVER);
        }
        let allowed = input.manager || self.level_of(&input.roles) == Level::Admin;
        if let Some(area) = input.control.strip_prefix("open:") {
            if !allowed {
                return private(input.interaction, NOT_ALLOWED);
            }
            let area = Area::from_name(area);
            if area == Area::Roles {
                self.want_roster();
            }
            // A key that failed to answer before gets another check when someone looks.
            let mut checks = Vec::new();
            if self.settings.lookups && self.lookups.key == KeyState::Unknown {
                let outcomes = self.lookups.check_key(now);
                checks = self.lookup_outcomes(outcomes, now);
            }
            let id = input.interaction.id;
            self.panels.open.insert(
                id,
                OpenPanel {
                    token: input.interaction.token.clone(),
                    used: now,
                    area,
                    changes: Vec::new(),
                },
            );
            let panel = self.panel_view(id, area);
            let mut actions = vec![Action::PanelRespond {
                interaction: input.interaction,
                response: PanelResponse::Open(panel),
            }];
            actions.extend(checks);
            return actions;
        }
        let Some((id, control)) = Control::parse(&input.control) else {
            return vec![];
        };
        if !allowed {
            return private(input.interaction, NOT_ALLOWED);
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
                if *area == Area::Roles {
                    self.want_roster();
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
            Control::Reset(area) => {
                for &key in area.keys() {
                    actions.extend(self.change(id, key, key.default_value(), input.user, now));
                }
            }
            Control::Rank(rank) => {
                let mut ranks = self.settings.roles.ranks.clone();
                ranks.retain(|(name, _)| name != rank);
                if let Some(role) = input.values.first().and_then(|id| id.parse().ok()) {
                    ranks.push((rank.clone(), role));
                }
                let new = SettingValue::Ranks(ranks);
                actions.extend(self.change(id, Key::RankRoles, new, input.user, now));
            }
            Control::Set(key) | Control::Toggle(key) | Control::Text(key) => {
                let new = match self.new_value(&control, *key, &input.values) {
                    Ok(new) => new,
                    Err(problem) => return private(input.interaction, problem),
                };
                actions.extend(self.change(id, *key, new, input.user, now));
            }
        }
        // Only a token whose answer updated the panel can edit it later. A form's modal and a
        // private reply cannot.
        let area = match self.panels.open.get_mut(&id) {
            // The idle time counts from the token that closes the panel.
            Some(open) => {
                open.token = input.interaction.token.clone();
                open.used = now;
                open.area
            }
            None => Area::Overview,
        };
        let panel = self.panel_view(id, area);
        actions.insert(
            0,
            Action::PanelRespond {
                interaction: input.interaction,
                response: PanelResponse::Update(panel),
            },
        );
        actions
    }

    // The new value from a picker, a toggle, or a form.
    fn new_value(
        &self,
        control: &Control,
        key: Key,
        values: &[String],
    ) -> Result<SettingValue, &'static str> {
        let first = values.first().map(String::as_str).unwrap_or_default();
        let ids: Vec<NonZeroU64> = values.iter().filter_map(|id| id.parse().ok()).collect();
        Ok(match (control, self.settings.get(key)) {
            (Control::Toggle(_), SettingValue::Flag(on)) => SettingValue::Flag(!on),
            (Control::Set(_), SettingValue::Channel(_)) => {
                SettingValue::Channel(ids.first().copied())
            }
            (Control::Set(_), SettingValue::Role(_)) => SettingValue::Role(ids.first().copied()),
            (Control::Set(_), SettingValue::Roles(_)) => SettingValue::Roles(ids),
            (Control::Set(_), SettingValue::Links(_)) => SettingValue::Links(if first == "none" {
                LinkEncoder::Placeholder
            } else {
                LinkEncoder::Pridge
            }),
            (Control::Text(_), SettingValue::Prefix(_)) => {
                let prefix = first.trim();
                if prefix.is_empty() || prefix.len() > 5 || prefix.contains(char::is_whitespace) {
                    return Err("Write the prefix as 1 to 5 characters without spaces.");
                }
                SettingValue::Prefix(prefix.into())
            }
            (Control::Text(_), SettingValue::Words(_)) => {
                SettingValue::Words(setting::words(first))
            }
            _ => return Err("This control does not change that setting."),
        })
    }

    fn form(&self, panel: NonZeroU64, key: Key) -> Option<PanelResponse> {
        let (title, label, value, long) = match self.settings.get(key) {
            SettingValue::Prefix(prefix) => (
                "Command prefix",
                "Prefix for commands in the game",
                prefix,
                false,
            ),
            SettingValue::Words(words) => (
                "Filtered words",
                "One word or phrase per line",
                words.join("\n"),
                true,
            ),
            _ => return None,
        };
        Some(PanelResponse::Form {
            id: Control::Text(key).id(panel),
            title: title.into(),
            label: label.into(),
            value,
            long,
        })
    }

    fn change(
        &mut self,
        panel: NonZeroU64,
        key: Key,
        new: SettingValue,
        member: NonZeroU64,
        now: Instant,
    ) -> Vec<Action> {
        if self.locked(key).is_some() {
            return vec![];
        }
        let old = self.settings.get(key);
        if old == new {
            return vec![];
        }
        let managed_before: Vec<NonZeroU64> = self.settings.roles.managed().collect();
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
        self.set_source(key, source);
        let mut actions = vec![Action::SaveSetting(change)];
        actions.push(Action::audit(Embed {
            author: Some("Settings".into()),
            icon_url: None,
            color: YELLOW,
            description: audit,
            fields: Vec::new(),
        }));
        if key.role_sync() {
            let dropped: Vec<NonZeroU64> = managed_before
                .into_iter()
                .filter(|role| !self.settings.roles.managed().any(|now| now == *role))
                .collect();
            actions.extend(self.resync_all(&dropped));
        }
        actions
    }

    pub(super) fn wall_time(&self, now: Instant) -> SystemTime {
        let since_start = self.started.map_or(Duration::ZERO, |start| now - start);
        self.settings.wall_start + since_start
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
            .filter_map(|id| self.panels.open.remove(&id))
            .map(|open| Action::EditPanel {
                token: open.token,
                panel: super::panel_view::closed(&open.changes),
            })
            .collect()
    }

    // An open Role sync page shows the ranks once the member list arrives.
    pub(super) fn show_ranks(&self) -> Vec<Action> {
        self.redraw_panels(|area| area == Area::Roles)
    }

    // Open panels show news, such as a checked API key, without a click.
    pub(super) fn redraw_panels(&self, shows: impl Fn(Area) -> bool) -> Vec<Action> {
        self.panels
            .open
            .iter()
            .filter(|(_, open)| shows(open.area))
            .map(|(&id, open)| Action::EditPanel {
                token: open.token.clone(),
                panel: self.panel_view(id, open.area),
            })
            .collect()
    }

    // The bot can be in more servers than the bridge's, and Manage Server in any of them would
    // open the panel. A deleted guild channel is in no server, so the bridge's own server can
    // still pick a new one. Before the setup, any server can.
    fn other_server(&self) -> bool {
        match (self.settings.guild_channel, &self.panels.access) {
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
        let counts = format!("{added} added, {removed} removed");
        return (
            format!("<@{member}> changed the filtered words: {counts}"),
            format!("<@{member}> changed the filtered words: {counts}."),
        );
    }
    let (old, new) = (old.describe(key), new.describe(key));
    (
        format!("<@{member}> changed the {}: {old} → {new}", key.label()),
        format!(
            "<@{member}> changed the {} from {old} to {new}.",
            key.label()
        ),
    )
}
