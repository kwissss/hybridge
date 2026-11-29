use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io;
use std::num::NonZeroU64;

use crate::bridge::LinkEncoder;

pub const HEALTH_PORT: u16 = 8080;
pub const CONFIG_FILE: &str = "/config/config.toml";
const DEFAULT_METRICS_PORT: u16 = 9090;

pub fn default_file() -> String {
    format!(
        r##"# Hybridge configuration
#
# Each key maps to an environment variable, and the variable wins over
# this file. For example, port in [metrics] is HYBRIDGE__METRICS__PORT.
# A secret can also come from a file that a variable names, for example
# HYBRIDGE__DISCORD__TOKEN_FILE=/run/secrets/discord-token.
#
# To set a value, remove the "#" in front of its key.

[discord]
# The Discord bot token. Required.
# token = ""
# The ID of the Discord channel for guild chat. Required.
# guild_channel = 0
# The ID of the Discord channel for officer chat. Without it, officer
# chat is not relayed.
# officer_channel = 0
# The ID of the Discord channel for alerts to operators, such as a muted
# bridge account. Without it, alerts go to the log only.
# admin_channel = 0
# The IDs of the Discord roles for officers and for operators. A member
# with several roles gets the highest level. Discord's Administrator
# permission grants nothing in the bridge.
# officer_roles = []
# operator_roles = []

[relay]
# How links from Discord appear in the game: "pridge" for tokens that the
# Pridge mod turns into clickable links, or "none" for [link] and [image].
# link_encoder = "pridge"
# Words and phrases that the game never sees. In Discord messages and
# names, each one becomes [censored]. The match ignores case and finds
# whole words only.
# blocked_words = []

[guild_activity]
# Post guild activity, such as joins, kicks, and promotions, on Discord.
# enabled = true
# The ID of a Discord channel for guild activity. Without it, they go to
# the guild bridge channel.
# channel = 0

[hypixel]
# Your Hypixel API key, from the Hypixel Developer Dashboard. Without it,
# lookups such as /level reply that they are not configured.
# api_key = ""

[commands]
# The prefix for commands in the game, such as !online.
# prefix = "!"

[metrics]
# Serve Prometheus metrics on their own port.
# enabled = true
# The metrics port. The health endpoints use port {HEALTH_PORT}.
# port = {DEFAULT_METRICS_PORT}
"##
    )
}

#[derive(Debug)]
pub struct Config {
    pub discord: Discord,
    pub relay: Relay,
    pub guild_activity: GuildActivity,
    pub hypixel: Hypixel,
    pub commands: Commands,
    pub metrics: Metrics,
}

impl Config {
    pub fn rows(&self) -> Vec<(String, String, String)> {
        fn row<T: Show>(key: &str, setting: &Setting<T>) -> (String, String, String) {
            (key.into(), setting.value.show(), setting.source.to_string())
        }
        vec![
            row("discord.token", &self.discord.token),
            row("discord.admin_channel", &self.discord.admin_channel),
            row("discord.officer_roles", &self.discord.officer_roles),
            row("discord.operator_roles", &self.discord.operator_roles),
            row("discord.guild_channel", &self.discord.guild_channel),
            row("discord.officer_channel", &self.discord.officer_channel),
            row("relay.link_encoder", &self.relay.link_encoder),
            row("relay.blocked_words", &self.relay.blocked_words),
            row("guild_activity.enabled", &self.guild_activity.enabled),
            row("guild_activity.channel", &self.guild_activity.channel),
            row("hypixel.api_key", &self.hypixel.api_key),
            row("commands.prefix", &self.commands.prefix),
            row("metrics.enabled", &self.metrics.enabled),
            row("metrics.port", &self.metrics.port),
        ]
    }

    // Guild activity goes to the guild bridge channel unless it has its own channel.
    pub fn guild_activity_channel(&self) -> Option<NonZeroU64> {
        self.guild_activity.enabled.value.then(|| {
            self.guild_activity
                .channel
                .value
                .unwrap_or(self.discord.guild_channel.value)
        })
    }
}

#[derive(Debug)]
pub struct GuildActivity {
    pub enabled: Setting<bool>,
    pub channel: Setting<Option<NonZeroU64>>,
}

#[derive(Debug)]
pub struct Hypixel {
    pub api_key: Setting<Option<Secret>>,
}

#[derive(Debug)]
pub struct Commands {
    pub prefix: Setting<String>,
}

#[derive(Debug)]
pub struct Discord {
    pub token: Setting<Secret>,
    pub guild_channel: Setting<NonZeroU64>,
    pub officer_channel: Setting<Option<NonZeroU64>>,
    pub admin_channel: Setting<Option<NonZeroU64>>,
    pub officer_roles: Setting<Vec<NonZeroU64>>,
    pub operator_roles: Setting<Vec<NonZeroU64>>,
}

#[derive(Debug)]
pub struct Relay {
    pub link_encoder: Setting<LinkEncoder>,
    pub blocked_words: Setting<Vec<String>>,
}

#[derive(Debug)]
pub struct Metrics {
    pub enabled: Setting<bool>,
    pub port: Setting<u16>,
}

#[derive(Debug)]
pub struct Setting<T> {
    pub value: T,
    pub source: Source,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Default,
    Env { var: String },
    SecretFile { var: String, path: String },
    ConfigFile { key: String },
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Source::Default => f.write_str("default"),
            Source::Env { var } => f.write_str(var),
            Source::SecretFile { var, path } => write!(f, "{var} ({path})"),
            Source::ConfigFile { key } => write!(f, "{key} in {CONFIG_FILE}"),
        }
    }
}

pub struct Secret(String);

impl Secret {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[hidden]")
    }
}

// A value as an operator writes it in the configuration, with secrets hidden.
trait Show {
    fn show(&self) -> String;
}

impl Show for Secret {
    fn show(&self) -> String {
        "[hidden]".into()
    }
}

impl Show for LinkEncoder {
    fn show(&self) -> String {
        match self {
            LinkEncoder::Pridge => "pridge",
            LinkEncoder::Placeholder => "none",
        }
        .into()
    }
}

impl Show for NonZeroU64 {
    fn show(&self) -> String {
        self.to_string()
    }
}

impl Show for bool {
    fn show(&self) -> String {
        self.to_string()
    }
}

impl Show for u16 {
    fn show(&self) -> String {
        self.to_string()
    }
}

impl Show for String {
    fn show(&self) -> String {
        self.clone()
    }
}

impl<T: Show> Show for Option<T> {
    fn show(&self) -> String {
        self.as_ref().map_or_else(|| "none".into(), Show::show)
    }
}

impl<T: Show> Show for Vec<T> {
    fn show(&self) -> String {
        if self.is_empty() {
            return "none".into();
        }
        self.iter().map(Show::show).collect::<Vec<_>>().join(", ")
    }
}

trait Value: Sized {
    const EXPECTED: &'static str;
    fn parse(text: &str) -> Option<Self>;
    fn from_toml(value: &toml::Value) -> Option<Self>;
}

impl Value for Vec<NonZeroU64> {
    const EXPECTED: &'static str = "a list of Discord role IDs";
    fn parse(text: &str) -> Option<Self> {
        text.split(',')
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(|id| id.parse().ok())
            .collect()
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        value
            .as_array()?
            .iter()
            .map(NonZeroU64::from_toml)
            .collect()
    }
}

impl Value for String {
    const EXPECTED: &'static str = "a string that is not empty";
    fn parse(text: &str) -> Option<Self> {
        (!text.is_empty()).then(|| text.to_string())
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        Self::parse(value.as_str()?)
    }
}

impl Value for Secret {
    const EXPECTED: &'static str = String::EXPECTED;
    fn parse(text: &str) -> Option<Self> {
        String::parse(text).map(Secret)
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        Self::parse(value.as_str()?)
    }
}

impl Value for bool {
    const EXPECTED: &'static str = "true or false";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok()
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        value.as_bool()
    }
}

impl Value for u16 {
    const EXPECTED: &'static str = "a port number from 1 to 65535";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok().filter(|&port| port != 0)
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        u16::try_from(value.as_integer()?)
            .ok()
            .filter(|&port| port != 0)
    }
}

impl Value for NonZeroU64 {
    const EXPECTED: &'static str = "a Discord channel ID";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok()
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        NonZeroU64::new(u64::try_from(value.as_integer()?).ok()?)
    }
}

impl Value for LinkEncoder {
    const EXPECTED: &'static str = "pridge or none";
    fn parse(text: &str) -> Option<Self> {
        match text {
            "pridge" => Some(LinkEncoder::Pridge),
            "none" => Some(LinkEncoder::Placeholder),
            _ => None,
        }
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        Self::parse(value.as_str()?)
    }
}

impl Value for Vec<String> {
    const EXPECTED: &'static str = "a list of words";
    fn parse(text: &str) -> Option<Self> {
        Some(
            text.split(',')
                .map(str::trim)
                .filter(|word| !word.is_empty())
                .map(String::from)
                .collect(),
        )
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        value
            .as_array()?
            .iter()
            .map(|word| word.as_str().map(String::from))
            .collect()
    }
}

impl<T: Value> Value for Option<T> {
    const EXPECTED: &'static str = T::EXPECTED;
    fn parse(text: &str) -> Option<Self> {
        T::parse(text).map(Some)
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        T::from_toml(value).map(Some)
    }
}

#[derive(Debug, PartialEq)]
pub enum ConfigError {
    Missing {
        var: String,
    },
    Invalid {
        source: Source,
        expected: &'static str,
    },
    HealthPortTaken {
        source: Source,
    },
    Conflict {
        var: String,
        file_var: String,
    },
    Unreadable {
        var: String,
        path: String,
        reason: String,
    },
    Unknown {
        source: Source,
    },
    Syntax {
        line: usize,
        reason: String,
    },
    NotUtf8 {
        var: String,
    },
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Missing { var } => write!(f, "{var} is required"),
            ConfigError::Invalid { source, expected } => write!(f, "{source} must be {expected}"),
            ConfigError::HealthPortTaken { source } => write!(
                f,
                "{source} must not be {HEALTH_PORT}, which the health endpoints use"
            ),
            ConfigError::Conflict { var, file_var } => {
                write!(f, "set {var} or {file_var}, not both")
            }
            ConfigError::Unreadable { var, path, reason } => {
                write!(f, "{var}: cannot read {path}: {reason}")
            }
            ConfigError::Unknown { source } => write!(f, "{source} is not a known setting"),
            ConfigError::Syntax { line, reason } => {
                write!(f, "{CONFIG_FILE}, line {line}: {reason}")
            }
            ConfigError::NotUtf8 { var } => write!(f, "{var} is not valid UTF-8"),
        }
    }
}

enum Lookup<T> {
    Unset,
    Failed,
    Found(Setting<T>),
}

enum Raw {
    Text(String),
    Toml(toml::Value),
}

fn var_name(section: &str, key: &str) -> String {
    format!(
        "HYBRIDGE__{}__{}",
        section.to_uppercase(),
        key.to_uppercase()
    )
}

struct Resolver<F> {
    env: BTreeMap<String, String>,
    file: toml::Table,
    read_file: F,
    known_vars: BTreeSet<String>,
    known_keys: BTreeSet<String>,
    errors: Vec<ConfigError>,
}

impl<F: Fn(&str) -> io::Result<String>> Resolver<F> {
    fn raw(&mut self, section: &str, key: &str) -> Lookup<Raw> {
        let var = var_name(section, key);
        let file_var = format!("{var}_FILE");
        let file_key = format!("{section}.{key}");
        self.known_vars.insert(var.clone());
        self.known_vars.insert(file_var.clone());
        self.known_keys.insert(file_key.clone());
        match (self.env.get(&var), self.env.get(&file_var)) {
            (None, None) => match self.file.get(section).and_then(|table| table.get(key)) {
                None => Lookup::Unset,
                Some(value) => Lookup::Found(Setting {
                    value: Raw::Toml(value.clone()),
                    source: Source::ConfigFile { key: file_key },
                }),
            },
            (Some(_), Some(_)) => {
                self.errors.push(ConfigError::Conflict { var, file_var });
                Lookup::Failed
            }
            (Some(text), None) => Lookup::Found(Setting {
                value: Raw::Text(text.clone()),
                source: Source::Env { var },
            }),
            (None, Some(path)) => match (self.read_file)(path) {
                Ok(text) => Lookup::Found(Setting {
                    value: Raw::Text(text.trim_end_matches(['\r', '\n']).to_string()),
                    source: Source::SecretFile {
                        var: file_var,
                        path: path.clone(),
                    },
                }),
                Err(error) => {
                    self.errors.push(ConfigError::Unreadable {
                        var: file_var,
                        path: path.clone(),
                        reason: error.to_string(),
                    });
                    Lookup::Failed
                }
            },
        }
    }

    fn lookup<T: Value>(&mut self, section: &str, key: &str) -> Lookup<T> {
        let raw = match self.raw(section, key) {
            Lookup::Found(raw) => raw,
            Lookup::Unset => return Lookup::Unset,
            Lookup::Failed => return Lookup::Failed,
        };
        let parsed = match &raw.value {
            Raw::Text(text) => T::parse(text),
            Raw::Toml(value) => T::from_toml(value),
        };
        match parsed {
            Some(value) => Lookup::Found(Setting {
                value,
                source: raw.source,
            }),
            None => {
                self.errors.push(ConfigError::Invalid {
                    source: raw.source,
                    expected: T::EXPECTED,
                });
                Lookup::Failed
            }
        }
    }

    fn required<T: Value>(&mut self, section: &str, key: &str) -> Option<Setting<T>> {
        match self.lookup(section, key) {
            Lookup::Found(setting) => Some(setting),
            Lookup::Failed => None,
            Lookup::Unset => {
                self.errors.push(ConfigError::Missing {
                    var: var_name(section, key),
                });
                None
            }
        }
    }

    fn optional<T: Value>(&mut self, section: &str, key: &str, default: T) -> Setting<T> {
        match self.lookup(section, key) {
            Lookup::Found(setting) => setting,
            Lookup::Unset | Lookup::Failed => Setting {
                value: default,
                source: Source::Default,
            },
        }
    }

    fn unknown_sources(&self) -> Vec<Source> {
        let vars = self
            .env
            .keys()
            .filter(|var| var.starts_with("HYBRIDGE__") && !self.known_vars.contains(*var))
            .map(|var| Source::Env { var: var.clone() });
        let keys = self.file.iter().flat_map(|(section, value)| match value {
            toml::Value::Table(table) => table
                .keys()
                .map(|key| format!("{section}.{key}"))
                .filter(|key| !self.known_keys.contains(key))
                .collect(),
            _ => vec![section.clone()],
        });
        vars.chain(keys.map(|key| Source::ConfigFile { key }))
            .collect()
    }
}

pub fn resolve(
    env: impl IntoIterator<Item = (OsString, OsString)>,
    config_file: Option<&str>,
    read_file: impl Fn(&str) -> io::Result<String>,
) -> Result<Config, Vec<ConfigError>> {
    let mut errors = Vec::new();
    let mut vars = BTreeMap::new();
    for (key, value) in env {
        let var = key.to_string_lossy().into_owned();
        match (key.into_string(), value.into_string()) {
            (Ok(key), Ok(value)) => {
                vars.insert(key, value);
            }
            _ if var.starts_with("HYBRIDGE__") => errors.push(ConfigError::NotUtf8 { var }),
            _ => {}
        }
    }
    let file = match config_file {
        None => toml::Table::new(),
        Some(text) => text.parse().unwrap_or_else(|error: toml::de::Error| {
            let start = error.span().map_or(0, |span| span.start);
            errors.push(ConfigError::Syntax {
                line: text[..start].matches('\n').count() + 1,
                reason: error.message().to_string(),
            });
            toml::Table::new()
        }),
    };
    let mut r = Resolver {
        env: vars,
        file,
        read_file,
        known_vars: BTreeSet::new(),
        known_keys: BTreeSet::new(),
        errors,
    };
    let token = r.required("discord", "token");
    let guild_channel = r.required("discord", "guild_channel");
    let officer_channel = r.optional("discord", "officer_channel", None);
    let admin_channel = r.optional("discord", "admin_channel", None);
    let officer_roles = r.optional("discord", "officer_roles", Vec::new());
    let operator_roles = r.optional("discord", "operator_roles", Vec::new());
    let link_encoder = r.optional("relay", "link_encoder", LinkEncoder::Pridge);
    let blocked_words = r.optional("relay", "blocked_words", Vec::new());
    let guild_activity = GuildActivity {
        enabled: r.optional("guild_activity", "enabled", true),
        channel: r.optional("guild_activity", "channel", None),
    };
    let hypixel = Hypixel {
        api_key: r.optional("hypixel", "api_key", None),
    };
    let commands = Commands {
        prefix: r.optional("commands", "prefix", "!".to_string()),
    };
    let metrics = Metrics {
        enabled: r.optional("metrics", "enabled", true),
        port: r.optional("metrics", "port", DEFAULT_METRICS_PORT),
    };
    if metrics.port.value == HEALTH_PORT {
        r.errors.push(ConfigError::HealthPortTaken {
            source: metrics.port.source.clone(),
        });
    }
    for source in r.unknown_sources() {
        r.errors.push(ConfigError::Unknown { source });
    }
    match (token, guild_channel) {
        (Some(token), Some(guild_channel)) if r.errors.is_empty() => Ok(Config {
            discord: Discord {
                token,
                guild_channel,
                officer_channel,
                admin_channel,
                officer_roles,
                operator_roles,
            },
            relay: Relay {
                link_encoder,
                blocked_words,
            },
            guild_activity,
            hypixel,
            commands,
            metrics,
        }),
        _ => Err(r.errors),
    }
}

#[cfg(test)]
mod tests;
