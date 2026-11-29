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
# The ID of the Discord channel for alerts to operators, such as a muted
# bridge account. Without it, alerts go to the log only.
# admin_channel = 0
# The IDs of the Discord roles for officers and for operators. A member
# with several roles gets the highest level. Discord's Administrator
# permission grants nothing in the bridge.
# officer_roles = []
# operator_roles = []

[relay]
# The ID of the Discord channel for guild chat. Required.
# guild_channel = 0
# The ID of the Discord channel for officer chat. Without it, officer
# chat is not relayed.
# officer_channel = 0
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
# the guild relay channel.
# channel = 0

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
            row("relay.guild_channel", &self.relay.guild_channel),
            row("relay.officer_channel", &self.relay.officer_channel),
            row("relay.link_encoder", &self.relay.link_encoder),
            row("relay.blocked_words", &self.relay.blocked_words),
            row("guild_activity.enabled", &self.guild_activity.enabled),
            row("guild_activity.channel", &self.guild_activity.channel),
            row("commands.prefix", &self.commands.prefix),
            row("metrics.enabled", &self.metrics.enabled),
            row("metrics.port", &self.metrics.port),
        ]
    }

    // Guild activity goes to the guild relay channel unless it has its own channel.
    pub fn guild_activity_channel(&self) -> Option<NonZeroU64> {
        self.guild_activity.enabled.value.then(|| {
            self.guild_activity
                .channel
                .value
                .unwrap_or(self.relay.guild_channel.value)
        })
    }
}

#[derive(Debug)]
pub struct GuildActivity {
    pub enabled: Setting<bool>,
    pub channel: Setting<Option<NonZeroU64>>,
}

#[derive(Debug)]
pub struct Commands {
    pub prefix: Setting<String>,
}

#[derive(Debug)]
pub struct Discord {
    pub token: Setting<Secret>,
    pub admin_channel: Setting<Option<NonZeroU64>>,
    pub officer_roles: Setting<Vec<NonZeroU64>>,
    pub operator_roles: Setting<Vec<NonZeroU64>>,
}

#[derive(Debug)]
pub struct Relay {
    pub guild_channel: Setting<NonZeroU64>,
    pub officer_channel: Setting<Option<NonZeroU64>>,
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
    let admin_channel = r.optional("discord", "admin_channel", None);
    let officer_roles = r.optional("discord", "officer_roles", Vec::new());
    let operator_roles = r.optional("discord", "operator_roles", Vec::new());
    let guild_channel = r.required("relay", "guild_channel");
    let officer_channel = r.optional("relay", "officer_channel", None);
    let link_encoder = r.optional("relay", "link_encoder", LinkEncoder::Pridge);
    let blocked_words = r.optional("relay", "blocked_words", Vec::new());
    let guild_activity = GuildActivity {
        enabled: r.optional("guild_activity", "enabled", true),
        channel: r.optional("guild_activity", "channel", None),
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
                admin_channel,
                officer_roles,
                operator_roles,
            },
            relay: Relay {
                guild_channel,
                officer_channel,
                link_encoder,
                blocked_words,
            },
            guild_activity,
            commands,
            metrics,
        }),
        _ => Err(r.errors),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::ffi::OsString;
    use std::io;
    use std::os::unix::ffi::OsStringExt;

    fn run(
        env: &[(&str, &str)],
        config_file: Option<&str>,
        files: &[(&str, &str)],
    ) -> Result<Config, Vec<ConfigError>> {
        let files: HashMap<String, String> = files
            .iter()
            .map(|(path, text)| (path.to_string(), text.to_string()))
            .collect();
        resolve(
            env.iter()
                .map(|(k, v)| (OsString::from(k), OsString::from(v))),
            config_file,
            |path| {
                files
                    .get(path)
                    .cloned()
                    .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
            },
        )
    }

    const TOKEN: (&str, &str) = ("HYBRIDGE__DISCORD__TOKEN", "t0ken");
    const CHANNEL: (&str, &str) = ("HYBRIDGE__RELAY__GUILD_CHANNEL", "1234567890");

    fn env_source(var: &str) -> Source {
        Source::Env { var: var.into() }
    }

    fn file_source(key: &str) -> Source {
        Source::ConfigFile { key: key.into() }
    }

    #[test]
    fn values_and_sources() {
        type Case<'a> = (
            &'a str,
            &'a [(&'a str, &'a str)],
            Option<&'a str>,
            &'a [(&'a str, &'a str)],
            fn(&Config) -> (String, Source),
            (&'a str, Source),
        );
        let cases: &[Case] = &[
            (
                "token from variable",
                &[TOKEN, CHANNEL],
                None,
                &[],
                |c| {
                    (
                        c.discord.token.value.expose().into(),
                        c.discord.token.source.clone(),
                    )
                },
                ("t0ken", env_source("HYBRIDGE__DISCORD__TOKEN")),
            ),
            (
                "metrics on by default",
                &[TOKEN, CHANNEL],
                None,
                &[],
                |c| {
                    (
                        c.metrics.enabled.value.to_string(),
                        c.metrics.enabled.source.clone(),
                    )
                },
                ("true", Source::Default),
            ),
            (
                "metrics port default",
                &[TOKEN, CHANNEL],
                None,
                &[],
                |c| {
                    (
                        c.metrics.port.value.to_string(),
                        c.metrics.port.source.clone(),
                    )
                },
                ("9090", Source::Default),
            ),
            (
                "variable overrides default",
                &[TOKEN, CHANNEL, ("HYBRIDGE__METRICS__PORT", "9100")],
                None,
                &[],
                |c| {
                    (
                        c.metrics.port.value.to_string(),
                        c.metrics.port.source.clone(),
                    )
                },
                ("9100", env_source("HYBRIDGE__METRICS__PORT")),
            ),
            (
                "metrics turned off",
                &[TOKEN, CHANNEL, ("HYBRIDGE__METRICS__ENABLED", "false")],
                None,
                &[],
                |c| {
                    (
                        c.metrics.enabled.value.to_string(),
                        c.metrics.enabled.source.clone(),
                    )
                },
                ("false", env_source("HYBRIDGE__METRICS__ENABLED")),
            ),
            (
                "token from secret file",
                &[
                    CHANNEL,
                    ("HYBRIDGE__DISCORD__TOKEN_FILE", "/run/secrets/token"),
                ],
                None,
                &[("/run/secrets/token", "s3cret\n")],
                |c| {
                    (
                        c.discord.token.value.expose().into(),
                        c.discord.token.source.clone(),
                    )
                },
                (
                    "s3cret",
                    Source::SecretFile {
                        var: "HYBRIDGE__DISCORD__TOKEN_FILE".into(),
                        path: "/run/secrets/token".into(),
                    },
                ),
            ),
            (
                "value from config file",
                &[TOKEN, CHANNEL],
                Some("[metrics]\nport = 9100\n"),
                &[],
                |c| {
                    (
                        c.metrics.port.value.to_string(),
                        c.metrics.port.source.clone(),
                    )
                },
                ("9100", file_source("metrics.port")),
            ),
            (
                "token from config file",
                &[CHANNEL],
                Some("[discord]\ntoken = \"f1le\"\n"),
                &[],
                |c| {
                    (
                        c.discord.token.value.expose().into(),
                        c.discord.token.source.clone(),
                    )
                },
                ("f1le", file_source("discord.token")),
            ),
            (
                "variable overrides config file",
                &[TOKEN, CHANNEL, ("HYBRIDGE__METRICS__ENABLED", "true")],
                Some("[metrics]\nenabled = false\n"),
                &[],
                |c| {
                    (
                        c.metrics.enabled.value.to_string(),
                        c.metrics.enabled.source.clone(),
                    )
                },
                ("true", env_source("HYBRIDGE__METRICS__ENABLED")),
            ),
            (
                "secret file overrides config file",
                &[
                    CHANNEL,
                    ("HYBRIDGE__DISCORD__TOKEN_FILE", "/run/secrets/token"),
                ],
                Some("[discord]\ntoken = \"f1le\"\n"),
                &[("/run/secrets/token", "s3cret")],
                |c| {
                    (
                        c.discord.token.value.expose().into(),
                        c.discord.token.source.clone(),
                    )
                },
                (
                    "s3cret",
                    Source::SecretFile {
                        var: "HYBRIDGE__DISCORD__TOKEN_FILE".into(),
                        path: "/run/secrets/token".into(),
                    },
                ),
            ),
            (
                "guild relay channel from variable",
                &[TOKEN, CHANNEL],
                None,
                &[],
                |c| {
                    (
                        c.relay.guild_channel.value.to_string(),
                        c.relay.guild_channel.source.clone(),
                    )
                },
                ("1234567890", env_source("HYBRIDGE__RELAY__GUILD_CHANNEL")),
            ),
            (
                "guild relay channel from config file",
                &[TOKEN],
                Some("[relay]\nguild_channel = 987654321\n"),
                &[],
                |c| {
                    (
                        c.relay.guild_channel.value.to_string(),
                        c.relay.guild_channel.source.clone(),
                    )
                },
                ("987654321", file_source("relay.guild_channel")),
            ),
            (
                "no officer relay channel by default",
                &[TOKEN, CHANNEL],
                None,
                &[],
                |c| {
                    (
                        format!("{:?}", c.relay.officer_channel.value),
                        c.relay.officer_channel.source.clone(),
                    )
                },
                ("None", Source::Default),
            ),
            (
                "officer relay channel from variable",
                &[TOKEN, CHANNEL, ("HYBRIDGE__RELAY__OFFICER_CHANNEL", "55")],
                None,
                &[],
                |c| {
                    (
                        format!("{:?}", c.relay.officer_channel.value),
                        c.relay.officer_channel.source.clone(),
                    )
                },
                ("Some(55)", env_source("HYBRIDGE__RELAY__OFFICER_CHANNEL")),
            ),
            (
                "officer relay channel from config file",
                &[TOKEN, CHANNEL],
                Some("[relay]\nofficer_channel = 66\n"),
                &[],
                |c| {
                    (
                        format!("{:?}", c.relay.officer_channel.value),
                        c.relay.officer_channel.source.clone(),
                    )
                },
                ("Some(66)", file_source("relay.officer_channel")),
            ),
            (
                "pridge link encoder by default",
                &[TOKEN, CHANNEL],
                None,
                &[],
                |c| {
                    (
                        format!("{:?}", c.relay.link_encoder.value),
                        c.relay.link_encoder.source.clone(),
                    )
                },
                ("Pridge", Source::Default),
            ),
            (
                "link encoder none from variable",
                &[TOKEN, CHANNEL, ("HYBRIDGE__RELAY__LINK_ENCODER", "none")],
                None,
                &[],
                |c| {
                    (
                        format!("{:?}", c.relay.link_encoder.value),
                        c.relay.link_encoder.source.clone(),
                    )
                },
                ("Placeholder", env_source("HYBRIDGE__RELAY__LINK_ENCODER")),
            ),
            (
                "link encoder from config file",
                &[TOKEN, CHANNEL],
                Some("[relay]\nlink_encoder = \"none\"\n"),
                &[],
                |c| {
                    (
                        format!("{:?}", c.relay.link_encoder.value),
                        c.relay.link_encoder.source.clone(),
                    )
                },
                ("Placeholder", file_source("relay.link_encoder")),
            ),
            (
                "no admin channel by default",
                &[TOKEN, CHANNEL],
                None,
                &[],
                |c| {
                    (
                        format!("{:?}", c.discord.admin_channel.value),
                        c.discord.admin_channel.source.clone(),
                    )
                },
                ("None", Source::Default),
            ),
            (
                "admin channel from variable",
                &[TOKEN, CHANNEL, ("HYBRIDGE__DISCORD__ADMIN_CHANNEL", "77")],
                None,
                &[],
                |c| {
                    (
                        format!("{:?}", c.discord.admin_channel.value),
                        c.discord.admin_channel.source.clone(),
                    )
                },
                ("Some(77)", env_source("HYBRIDGE__DISCORD__ADMIN_CHANNEL")),
            ),
            (
                "no blocked words by default",
                &[TOKEN, CHANNEL],
                None,
                &[],
                |c| {
                    (
                        format!("{:?}", c.relay.blocked_words.value),
                        c.relay.blocked_words.source.clone(),
                    )
                },
                ("[]", Source::Default),
            ),
            (
                "blocked words from variable, comma-separated",
                &[
                    TOKEN,
                    CHANNEL,
                    ("HYBRIDGE__RELAY__BLOCKED_WORDS", "bad, very bad ,,worse"),
                ],
                None,
                &[],
                |c| {
                    (
                        format!("{:?}", c.relay.blocked_words.value),
                        c.relay.blocked_words.source.clone(),
                    )
                },
                (
                    r#"["bad", "very bad", "worse"]"#,
                    env_source("HYBRIDGE__RELAY__BLOCKED_WORDS"),
                ),
            ),
            (
                "blocked words from config file",
                &[TOKEN, CHANNEL],
                Some("[relay]\nblocked_words = [\"bad\", \"worse\"]\n"),
                &[],
                |c| {
                    (
                        format!("{:?}", c.relay.blocked_words.value),
                        c.relay.blocked_words.source.clone(),
                    )
                },
                (r#"["bad", "worse"]"#, file_source("relay.blocked_words")),
            ),
            (
                "guild activity on by default",
                &[TOKEN, CHANNEL],
                None,
                &[],
                |c| {
                    (
                        c.guild_activity.enabled.value.to_string(),
                        c.guild_activity.enabled.source.clone(),
                    )
                },
                ("true", Source::Default),
            ),
            (
                "guild activity channel from variable",
                &[TOKEN, CHANNEL, ("HYBRIDGE__GUILD_ACTIVITY__CHANNEL", "88")],
                None,
                &[],
                |c| {
                    (
                        format!("{:?}", c.guild_activity.channel.value),
                        c.guild_activity.channel.source.clone(),
                    )
                },
                ("Some(88)", env_source("HYBRIDGE__GUILD_ACTIVITY__CHANNEL")),
            ),
            (
                "no operator roles by default",
                &[TOKEN, CHANNEL],
                None,
                &[],
                |c| {
                    (
                        format!("{:?}", c.discord.operator_roles.value),
                        c.discord.operator_roles.source.clone(),
                    )
                },
                ("[]", Source::Default),
            ),
            (
                "officer roles from variable",
                &[
                    TOKEN,
                    CHANNEL,
                    ("HYBRIDGE__DISCORD__OFFICER_ROLES", "11, 12"),
                ],
                None,
                &[],
                |c| {
                    (
                        format!("{:?}", c.discord.officer_roles.value),
                        c.discord.officer_roles.source.clone(),
                    )
                },
                ("[11, 12]", env_source("HYBRIDGE__DISCORD__OFFICER_ROLES")),
            ),
            (
                "operator roles from config file",
                &[TOKEN, CHANNEL],
                Some("[discord]\noperator_roles = [13]\n"),
                &[],
                |c| {
                    (
                        format!("{:?}", c.discord.operator_roles.value),
                        c.discord.operator_roles.source.clone(),
                    )
                },
                ("[13]", file_source("discord.operator_roles")),
            ),
            (
                "command prefix by default",
                &[TOKEN, CHANNEL],
                None,
                &[],
                |c| {
                    (
                        c.commands.prefix.value.clone(),
                        c.commands.prefix.source.clone(),
                    )
                },
                ("!", Source::Default),
            ),
            (
                "command prefix from config file",
                &[TOKEN, CHANNEL],
                Some("[commands]\nprefix = \"?\"\n"),
                &[],
                |c| {
                    (
                        c.commands.prefix.value.clone(),
                        c.commands.prefix.source.clone(),
                    )
                },
                ("?", file_source("commands.prefix")),
            ),
        ];
        for (name, env, config_file, files, pick, (value, source)) in cases {
            let config = run(env, *config_file, files).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(pick(&config), (value.to_string(), source.clone()), "{name}");
        }
    }

    #[test]
    fn rows_show_values_and_sources_without_secrets() {
        let config = run(&[TOKEN, CHANNEL], None, &[]).unwrap();
        let rows = config.rows();
        let row = |key: &str| {
            rows.iter()
                .find(|row| row.0 == key)
                .map(|(_, value, source)| (value.as_str(), source.as_str()))
        };
        assert_eq!(
            row("discord.token"),
            Some(("[hidden]", "HYBRIDGE__DISCORD__TOKEN"))
        );
        assert_eq!(
            row("relay.guild_channel"),
            Some(("1234567890", "HYBRIDGE__RELAY__GUILD_CHANNEL"))
        );
        assert_eq!(row("metrics.port"), Some(("9090", "default")));
        assert_eq!(row("commands.prefix"), Some(("!", "default")));
        assert_eq!(row("relay.officer_channel"), Some(("none", "default")));
        assert_eq!(row("relay.link_encoder"), Some(("pridge", "default")));
        assert_eq!(row("relay.blocked_words"), Some(("none", "default")));
        assert_eq!(rows.len(), 13);
        assert!(!format!("{rows:?}").contains("t0ken"));
    }

    #[test]
    fn rows_show_values_as_they_are_written() {
        let env = [
            TOKEN,
            CHANNEL,
            ("HYBRIDGE__RELAY__OFFICER_CHANNEL", "55"),
            ("HYBRIDGE__RELAY__BLOCKED_WORDS", "bad,worse"),
            ("HYBRIDGE__DISCORD__OPERATOR_ROLES", "7,8"),
            ("HYBRIDGE__RELAY__LINK_ENCODER", "none"),
        ];
        let rows = run(&env, None, &[]).unwrap().rows();
        let value = |key: &str| {
            rows.iter()
                .find(|row| row.0 == key)
                .map(|row| row.1.clone())
                .unwrap()
        };
        assert_eq!(value("relay.officer_channel"), "55");
        assert_eq!(value("relay.blocked_words"), "bad, worse");
        assert_eq!(value("discord.operator_roles"), "7, 8");
        assert_eq!(value("relay.link_encoder"), "none");
        assert_eq!(value("guild_activity.enabled"), "true");
    }

    #[test]
    fn guild_activity_channel() {
        let cases = [
            (
                "guild relay channel by default",
                &[TOKEN, CHANNEL][..],
                Some(1234567890),
            ),
            (
                "own channel",
                &[TOKEN, CHANNEL, ("HYBRIDGE__GUILD_ACTIVITY__CHANNEL", "88")][..],
                Some(88),
            ),
            (
                "turned off",
                &[
                    TOKEN,
                    CHANNEL,
                    ("HYBRIDGE__GUILD_ACTIVITY__CHANNEL", "88"),
                    ("HYBRIDGE__GUILD_ACTIVITY__ENABLED", "false"),
                ][..],
                None,
            ),
        ];
        for (name, env, expected) in cases {
            let config = run(env, None, &[]).unwrap();
            assert_eq!(
                config.guild_activity_channel(),
                expected.map(|id| NonZeroU64::new(id).unwrap()),
                "{name}"
            );
        }
    }

    #[test]
    fn syntax_error_names_the_line() {
        let errors = run(&[TOKEN, CHANNEL], Some("[metrics]\nport = = 1\n"), &[]).unwrap_err();
        assert!(
            matches!(errors.as_slice(), [ConfigError::Syntax { line: 2, .. }]),
            "{errors:?}"
        );
    }

    #[test]
    fn default_file_changes_nothing() {
        let default_file = default_file();
        let config = run(&[TOKEN, CHANNEL], Some(&default_file), &[]).unwrap();
        assert_eq!(config.metrics.enabled.source, Source::Default);
        assert_eq!(config.metrics.port.source, Source::Default);
        assert!(default_file.contains("# token = "), "{default_file}");
        assert!(default_file.contains("# port = 9090"), "{default_file}");
        assert!(
            default_file.contains("# guild_channel = "),
            "{default_file}"
        );
        assert!(
            default_file.contains("# officer_channel = "),
            "{default_file}"
        );
        assert_eq!(config.relay.officer_channel.source, Source::Default);
        assert_eq!(config.relay.link_encoder.source, Source::Default);
        assert_eq!(config.relay.blocked_words.source, Source::Default);
        assert_eq!(config.discord.admin_channel.source, Source::Default);
        assert_eq!(config.guild_activity.enabled.source, Source::Default);
        assert_eq!(config.guild_activity.channel.source, Source::Default);
        assert_eq!(config.commands.prefix.source, Source::Default);
        assert!(default_file.contains("[guild_activity]"), "{default_file}");
        assert!(
            default_file.contains("# officer_roles = []"),
            "{default_file}"
        );
        assert!(
            default_file.contains("# operator_roles = []"),
            "{default_file}"
        );
        assert!(default_file.contains("# prefix = \"!\""), "{default_file}");
        assert!(
            default_file.contains("# admin_channel = "),
            "{default_file}"
        );
        assert!(
            default_file.contains("# blocked_words = []"),
            "{default_file}"
        );
        assert!(
            default_file.contains("# link_encoder = \"pridge\""),
            "{default_file}"
        );
        assert!(default_file.contains("port 8080"), "{default_file}");
    }

    #[test]
    fn variables_that_are_not_utf8() {
        let env = [
            (
                OsString::from("HYBRIDGE__DISCORD__TOKEN"),
                OsString::from("t0ken"),
            ),
            (
                OsString::from("HYBRIDGE__RELAY__GUILD_CHANNEL"),
                OsString::from("1234567890"),
            ),
            (
                OsString::from("HYBRIDGE__METRICS__ENABLED"),
                OsString::from_vec(b"tru\xffe".to_vec()),
            ),
            (
                OsString::from_vec(b"HYBRIDGE__METRICS__PO\xffRT".to_vec()),
                OsString::from("9100"),
            ),
            (
                OsString::from("UNRELATED"),
                OsString::from_vec(b"\xff".to_vec()),
            ),
        ];
        let errors = resolve(env, None, |_| unreachable!()).unwrap_err();
        assert_eq!(
            errors,
            [
                ConfigError::NotUtf8 {
                    var: "HYBRIDGE__METRICS__ENABLED".into(),
                },
                ConfigError::NotUtf8 {
                    var: "HYBRIDGE__METRICS__PO\u{fffd}RT".into(),
                },
            ]
        );
    }

    #[test]
    fn secrets_are_hidden() {
        let config = run(&[TOKEN, CHANNEL], None, &[]).unwrap();
        let shown = format!("{config:?}");
        assert!(!shown.contains("t0ken"), "{shown}");
        assert!(shown.contains("[hidden]"), "{shown}");
    }

    #[test]
    fn error_messages() {
        let cases = [
            (
                ConfigError::Missing {
                    var: "HYBRIDGE__DISCORD__TOKEN".into(),
                },
                "HYBRIDGE__DISCORD__TOKEN is required",
            ),
            (
                ConfigError::Invalid {
                    source: env_source("HYBRIDGE__METRICS__PORT"),
                    expected: "a port number from 1 to 65535",
                },
                "HYBRIDGE__METRICS__PORT must be a port number from 1 to 65535",
            ),
            (
                ConfigError::Conflict {
                    var: "HYBRIDGE__DISCORD__TOKEN".into(),
                    file_var: "HYBRIDGE__DISCORD__TOKEN_FILE".into(),
                },
                "set HYBRIDGE__DISCORD__TOKEN or HYBRIDGE__DISCORD__TOKEN_FILE, not both",
            ),
            (
                ConfigError::Unreadable {
                    var: "HYBRIDGE__DISCORD__TOKEN_FILE".into(),
                    path: "/run/secrets/nope".into(),
                    reason: "entity not found".into(),
                },
                "HYBRIDGE__DISCORD__TOKEN_FILE: cannot read /run/secrets/nope: entity not found",
            ),
            (
                ConfigError::Unknown {
                    source: env_source("HYBRIDGE__METRICS__PROT"),
                },
                "HYBRIDGE__METRICS__PROT is not a known setting",
            ),
            (
                ConfigError::Invalid {
                    source: file_source("metrics.port"),
                    expected: "a port number from 1 to 65535",
                },
                "metrics.port in /config/config.toml must be a port number from 1 to 65535",
            ),
            (
                ConfigError::Syntax {
                    line: 2,
                    reason: "invalid string".into(),
                },
                "/config/config.toml, line 2: invalid string",
            ),
            (
                ConfigError::HealthPortTaken {
                    source: env_source("HYBRIDGE__METRICS__PORT"),
                },
                "HYBRIDGE__METRICS__PORT must not be 8080, which the health endpoints use",
            ),
            (
                ConfigError::Unknown {
                    source: file_source("metrics.prot"),
                },
                "metrics.prot in /config/config.toml is not a known setting",
            ),
            (
                ConfigError::NotUtf8 {
                    var: "HYBRIDGE__METRICS__ENABLED".into(),
                },
                "HYBRIDGE__METRICS__ENABLED is not valid UTF-8",
            ),
        ];
        for (error, expected) in cases {
            assert_eq!(error.to_string(), expected);
        }
    }

    #[test]
    fn errors() {
        type Case<'a> = (
            &'a str,
            &'a [(&'a str, &'a str)],
            Option<&'a str>,
            &'a [(&'a str, &'a str)],
            &'a [ConfigError],
        );
        let cases: &[Case] = &[
            (
                "missing token",
                &[CHANNEL],
                None,
                &[],
                &[ConfigError::Missing {
                    var: "HYBRIDGE__DISCORD__TOKEN".into(),
                }],
            ),
            (
                "empty token",
                &[CHANNEL, ("HYBRIDGE__DISCORD__TOKEN", "")],
                None,
                &[],
                &[ConfigError::Invalid {
                    source: env_source("HYBRIDGE__DISCORD__TOKEN"),
                    expected: "a string that is not empty",
                }],
            ),
            (
                "all errors at once",
                &[
                    CHANNEL,
                    ("HYBRIDGE__METRICS__ENABLED", "yes"),
                    ("HYBRIDGE__METRICS__PORT", "70000"),
                ],
                None,
                &[],
                &[
                    ConfigError::Missing {
                        var: "HYBRIDGE__DISCORD__TOKEN".into(),
                    },
                    ConfigError::Invalid {
                        source: env_source("HYBRIDGE__METRICS__ENABLED"),
                        expected: "true or false",
                    },
                    ConfigError::Invalid {
                        source: env_source("HYBRIDGE__METRICS__PORT"),
                        expected: "a port number from 1 to 65535",
                    },
                ],
            ),
            (
                "variable and secret file both set",
                &[
                    TOKEN,
                    CHANNEL,
                    ("HYBRIDGE__DISCORD__TOKEN_FILE", "/run/secrets/token"),
                ],
                None,
                &[("/run/secrets/token", "s3cret")],
                &[ConfigError::Conflict {
                    var: "HYBRIDGE__DISCORD__TOKEN".into(),
                    file_var: "HYBRIDGE__DISCORD__TOKEN_FILE".into(),
                }],
            ),
            (
                "unreadable secret file",
                &[
                    CHANNEL,
                    ("HYBRIDGE__DISCORD__TOKEN_FILE", "/run/secrets/nope"),
                ],
                None,
                &[],
                &[ConfigError::Unreadable {
                    var: "HYBRIDGE__DISCORD__TOKEN_FILE".into(),
                    path: "/run/secrets/nope".into(),
                    reason: "entity not found".into(),
                }],
            ),
            (
                "port zero",
                &[TOKEN, CHANNEL, ("HYBRIDGE__METRICS__PORT", "0")],
                None,
                &[],
                &[ConfigError::Invalid {
                    source: env_source("HYBRIDGE__METRICS__PORT"),
                    expected: "a port number from 1 to 65535",
                }],
            ),
            (
                "metrics port taken by the health endpoints",
                &[TOKEN, CHANNEL, ("HYBRIDGE__METRICS__PORT", "8080")],
                None,
                &[],
                &[ConfigError::HealthPortTaken {
                    source: env_source("HYBRIDGE__METRICS__PORT"),
                }],
            ),
            (
                "unknown variable",
                &[
                    TOKEN,
                    CHANNEL,
                    ("HYBRIDGE__METRICS__PROT", "9100"),
                    ("HYBRIDGE_SERVICE_HOST", "10.0.0.1"),
                ],
                None,
                &[],
                &[ConfigError::Unknown {
                    source: env_source("HYBRIDGE__METRICS__PROT"),
                }],
            ),
            (
                "wrong type in config file",
                &[TOKEN, CHANNEL],
                Some("[metrics]\nport = \"high\"\nenabled = 1\n"),
                &[],
                &[
                    ConfigError::Invalid {
                        source: file_source("metrics.enabled"),
                        expected: "true or false",
                    },
                    ConfigError::Invalid {
                        source: file_source("metrics.port"),
                        expected: "a port number from 1 to 65535",
                    },
                ],
            ),
            (
                "unknown keys in config file",
                &[TOKEN, CHANNEL],
                Some("token = \"x\"\n[metrics]\nprot = 9100\n[relay]\nchannel = 1\n"),
                &[],
                &[
                    ConfigError::Unknown {
                        source: file_source("metrics.prot"),
                    },
                    ConfigError::Unknown {
                        source: file_source("relay.channel"),
                    },
                    ConfigError::Unknown {
                        source: file_source("token"),
                    },
                ],
            ),
            (
                "config file values of the wrong type",
                &[CHANNEL],
                Some("[discord]\ntoken = 123\n[metrics]\nenabled = \"true\"\nport = 9100.0\n"),
                &[],
                &[
                    ConfigError::Invalid {
                        source: file_source("discord.token"),
                        expected: "a string that is not empty",
                    },
                    ConfigError::Invalid {
                        source: file_source("metrics.enabled"),
                        expected: "true or false",
                    },
                    ConfigError::Invalid {
                        source: file_source("metrics.port"),
                        expected: "a port number from 1 to 65535",
                    },
                ],
            ),
            (
                "port as a string in config file",
                &[TOKEN, CHANNEL],
                Some("[metrics]\nport = \"9100\"\n"),
                &[],
                &[ConfigError::Invalid {
                    source: file_source("metrics.port"),
                    expected: "a port number from 1 to 65535",
                }],
            ),
            (
                "missing guild relay channel",
                &[TOKEN],
                None,
                &[],
                &[ConfigError::Missing {
                    var: "HYBRIDGE__RELAY__GUILD_CHANNEL".into(),
                }],
            ),
            (
                "guild relay channel that is not an ID",
                &[TOKEN, ("HYBRIDGE__RELAY__GUILD_CHANNEL", "general")],
                None,
                &[],
                &[ConfigError::Invalid {
                    source: env_source("HYBRIDGE__RELAY__GUILD_CHANNEL"),
                    expected: "a Discord channel ID",
                }],
            ),
            (
                "officer relay channel that is not an ID",
                &[
                    TOKEN,
                    CHANNEL,
                    ("HYBRIDGE__RELAY__OFFICER_CHANNEL", "officers"),
                ],
                None,
                &[],
                &[ConfigError::Invalid {
                    source: env_source("HYBRIDGE__RELAY__OFFICER_CHANNEL"),
                    expected: "a Discord channel ID",
                }],
            ),
            (
                "unknown link encoder",
                &[TOKEN, CHANNEL, ("HYBRIDGE__RELAY__LINK_ENCODER", "stuf")],
                None,
                &[],
                &[ConfigError::Invalid {
                    source: env_source("HYBRIDGE__RELAY__LINK_ENCODER"),
                    expected: "pridge or none",
                }],
            ),
            (
                "blocked words that are not a list of strings",
                &[TOKEN, CHANNEL],
                Some("[relay]\nblocked_words = [\"bad\", 3]\n"),
                &[],
                &[ConfigError::Invalid {
                    source: file_source("relay.blocked_words"),
                    expected: "a list of words",
                }],
            ),
            (
                "role that is not an ID",
                &[
                    TOKEN,
                    CHANNEL,
                    ("HYBRIDGE__DISCORD__OPERATOR_ROLES", "11,admins"),
                ],
                None,
                &[],
                &[ConfigError::Invalid {
                    source: env_source("HYBRIDGE__DISCORD__OPERATOR_ROLES"),
                    expected: "a list of Discord role IDs",
                }],
            ),
            (
                "empty command prefix",
                &[TOKEN, CHANNEL, ("HYBRIDGE__COMMANDS__PREFIX", "")],
                None,
                &[],
                &[ConfigError::Invalid {
                    source: env_source("HYBRIDGE__COMMANDS__PREFIX"),
                    expected: "a string that is not empty",
                }],
            ),
            (
                "guild relay channel zero",
                &[TOKEN, ("HYBRIDGE__RELAY__GUILD_CHANNEL", "0")],
                None,
                &[],
                &[ConfigError::Invalid {
                    source: env_source("HYBRIDGE__RELAY__GUILD_CHANNEL"),
                    expected: "a Discord channel ID",
                }],
            ),
        ];
        for (name, env, config_file, files, expected) in cases {
            assert_eq!(
                run(env, *config_file, files).unwrap_err(),
                *expected,
                "{name}"
            );
        }
    }
}
