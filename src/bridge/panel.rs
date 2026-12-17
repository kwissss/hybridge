use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::commands::{Level, failure_embed};
use super::embeds::{Embed, YELLOW};
use super::joining::{self, PLAYER};
use super::lookups::KeyState;
use super::panel_pages::{Answer, Area, Control};
use super::setting::{self, Key, SettingValue};
use super::{
    Action, Chat, Core, FormField, Interaction, LinkEncoder, PanelResponse, Response, durations,
    in_game,
};
use crate::config::Source;

// A panel without use for this long closes, before Discord's 15-minute interaction token
// expires.
const IDLE: Duration = Duration::from_secs(600);
const HISTORY: usize = 5;
const NOT_ALLOWED: &str = "Only admins can change settings.";
const OFFICERS_ONLY: &str = "Only officers can use this page.";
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
        let level = if input.manager {
            Level::Admin
        } else {
            self.level_of(&input.roles)
        };
        let id = input.interaction.id;
        if let Some(area) = input.control.strip_prefix("open:") {
            let area = Area::from_name(area);
            if level < area.level() {
                return private(input.interaction, refusal(area.level()));
            }
            let opened = self.area_opened(id, area, now);
            // A key that failed to answer before gets another check when someone looks.
            let mut checks = Vec::new();
            if self.settings.lookups && self.lookups.key == KeyState::Unknown {
                let outcomes = self.lookups.check_key(now);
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
                },
            );
            let panel = self.panel_view(id, area, level);
            let mut actions = vec![Action::PanelRespond {
                interaction: input.interaction,
                response: PanelResponse::Open(panel),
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
                match self.page_control(id, *area, action, &input, level, now) {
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

    // A page that shows the game's state reads it each time it opens.
    fn area_opened(&mut self, panel: NonZeroU64, area: Area, now: Instant) -> Vec<Action> {
        match area {
            Area::Roles => self.want_roster(),
            Area::Motd => self.motd_opened(panel),
            Area::Members => return self.members_opened(panel, now),
            _ => {}
        }
        vec![]
    }

    fn page_control(
        &mut self,
        panel: NonZeroU64,
        area: Area,
        action: &str,
        input: &PanelInput,
        level: Level,
        now: Instant,
    ) -> Answer {
        match area {
            Area::Motd => self.motd_control(panel, action, input, now),
            Area::Members => Answer::Redraw(self.members_control(panel, action)),
            Area::Bans => self.bans_control(panel, action, input, level, now),
            Area::Joining => Answer::Redraw(self.joining_control(action, input, now)),
            _ => Answer::Redraw(vec![]),
        }
    }

    // The new value from a picker, a toggle, or a form.
    fn new_value(
        &self,
        control: &Control,
        key: Key,
        values: &[String],
    ) -> Result<SettingValue, String> {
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
                    return Err("Write the prefix as 1 to 5 characters without spaces.".into());
                }
                SettingValue::Prefix(prefix.into())
            }
            (Control::Text(_), SettingValue::Words(_)) => {
                SettingValue::Words(setting::words(first))
            }
            (Control::Text(_), SettingValue::Level(_)) => SettingValue::Level(
                first
                    .trim()
                    .parse()
                    .map_err(|_| "Write the level as a whole number, such as 100.")?,
            ),
            (Control::Text(_), SettingValue::Template(_)) => SettingValue::Template(
                joining::welcome_template(first, &self.settings.filtered_words)?,
            ),
            (Control::Text(_), SettingValue::Duration(_)) => {
                SettingValue::Duration(durations::parse(first).ok_or(durations::UNREADABLE)?)
            }
            (Control::Text(_), SettingValue::Limit(_)) => match first.trim() {
                off if off.eq_ignore_ascii_case("off") => SettingValue::Limit(None),
                number => SettingValue::Limit(Some(
                    number
                        .parse()
                        .map_err(|_| "Write the limit as a whole number, such as 10, or off.")?,
                )),
            },
            _ => return Err("This control does not change that setting.".into()),
        })
    }

    fn form(&self, panel: NonZeroU64, key: Key) -> Option<PanelResponse> {
        let (title, field) = match self.settings.get(key) {
            SettingValue::Prefix(prefix) => (
                "Command prefix",
                FormField {
                    label: "Prefix for commands in the game".into(),
                    value: prefix,
                    long: false,
                    max_length: 5,
                    required: true,
                },
            ),
            SettingValue::Words(words) => (
                "Filtered words",
                FormField {
                    label: "One word or phrase per line".into(),
                    value: words.join("\n"),
                    long: true,
                    max_length: 4000,
                    required: false,
                },
            ),
            SettingValue::Level(level) => (
                "Minimum SkyBlock level",
                FormField {
                    label: "Level for auto-accept, 0 for none".into(),
                    value: level.to_string(),
                    long: false,
                    max_length: 3,
                    required: true,
                },
            ),
            SettingValue::Template(template) => (
                "Welcome message",
                FormField {
                    label: format!("{PLAYER} becomes the player's name"),
                    value: template,
                    long: true,
                    max_length: in_game::line_room(Chat::Guild) as u16,
                    required: true,
                },
            ),
            SettingValue::Duration(length) => (
                "Longest inactivity notice",
                FormField {
                    label: "Duration, such as 30d or 2 weeks".into(),
                    value: durations::hypixel(length),
                    long: false,
                    max_length: 32,
                    required: true,
                },
            ),
            SettingValue::Limit(most) => {
                let (title, actions) = match key {
                    Key::KickLimit => ("Kick limit", "Kicks"),
                    Key::MuteLimit => ("Mute limit", "Mutes"),
                    _ => ("Ban limit", "Bans"),
                };
                let field = FormField {
                    label: format!("{actions} a day for each officer, or off"),
                    value: most.map_or("off".into(), |most| most.to_string()),
                    long: false,
                    max_length: 5,
                    required: true,
                };
                (title, field)
            }
            _ => return None,
        };
        Some(PanelResponse::Form {
            id: Control::Text(key).id(panel),
            title: title.into(),
            fields: vec![field],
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
        if key == Key::WaitlistChannel {
            actions.extend(self.waitlist_moved(now));
            self.read_slots(now);
        }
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
            .filter_map(|id| {
                self.motd_closed(id);
                self.members_closed(id);
                self.panels.open.remove(&id)
            })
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
                panel: self.panel_view(id, open.area, open.level),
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
