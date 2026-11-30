use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io;
use std::num::NonZeroU64;

use crate::bridge::LinkEncoder;

mod values;

pub use values::{RankRoles, Secret};
use values::{Show, Value};

pub const HEALTH_PORT: u16 = 8080;
const DEFAULT_METRICS_PORT: u16 = 9090;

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
            row("discord.linked_role", &self.discord.linked_role),
            row("discord.member_role", &self.discord.member_role),
            row("discord.rank_roles", &self.discord.rank_roles),
            row("discord.sync_nicknames", &self.discord.sync_nicknames),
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
        self.guild_activity
            .enabled
            .value
            .then(|| {
                self.guild_activity
                    .channel
                    .value
                    .or(self.discord.guild_channel.value)
            })
            .flatten()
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
    pub guild_channel: Setting<Option<NonZeroU64>>,
    pub officer_channel: Setting<Option<NonZeroU64>>,
    pub admin_channel: Setting<Option<NonZeroU64>>,
    pub officer_roles: Setting<Vec<NonZeroU64>>,
    pub operator_roles: Setting<Vec<NonZeroU64>>,
    pub linked_role: Setting<Option<NonZeroU64>>,
    pub member_role: Setting<Option<NonZeroU64>>,
    pub rank_roles: Setting<RankRoles>,
    pub sync_nicknames: Setting<bool>,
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
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Source::Default => f.write_str("default"),
            Source::Env { var } => f.write_str(var),
            Source::SecretFile { var, path } => write!(f, "{var} ({path})"),
        }
    }
}

impl<T: Value> Value for Option<T> {
    const EXPECTED: &'static str = T::EXPECTED;
    fn parse(text: &str) -> Option<Self> {
        T::parse(text).map(Some)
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
            ConfigError::NotUtf8 { var } => write!(f, "{var} is not valid UTF-8"),
        }
    }
}

enum Lookup<T> {
    Unset,
    Failed,
    Found(Setting<T>),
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
    read_file: F,
    known_vars: BTreeSet<String>,
    errors: Vec<ConfigError>,
}

impl<F: Fn(&str) -> io::Result<String>> Resolver<F> {
    fn raw(&mut self, section: &str, key: &str) -> Lookup<String> {
        let var = var_name(section, key);
        let file_var = format!("{var}_FILE");
        self.known_vars.insert(var.clone());
        self.known_vars.insert(file_var.clone());
        match (self.env.get(&var), self.env.get(&file_var)) {
            (None, None) => Lookup::Unset,
            (Some(_), Some(_)) => {
                self.errors.push(ConfigError::Conflict { var, file_var });
                Lookup::Failed
            }
            (Some(text), None) => Lookup::Found(Setting {
                value: text.clone(),
                source: Source::Env { var },
            }),
            (None, Some(path)) => match (self.read_file)(path) {
                Ok(text) => Lookup::Found(Setting {
                    value: text.trim_end_matches(['\r', '\n']).to_string(),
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
        match T::parse(&raw.value) {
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
        self.env
            .keys()
            .filter(|var| var.starts_with("HYBRIDGE__") && !self.known_vars.contains(*var))
            .map(|var| Source::Env { var: var.clone() })
            .collect()
    }
}

pub fn resolve(
    env: impl IntoIterator<Item = (OsString, OsString)>,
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
    let mut r = Resolver {
        env: vars,
        read_file,
        known_vars: BTreeSet::new(),
        errors,
    };
    let token = r.required("discord", "token");
    let guild_channel = r.optional("discord", "guild_channel", None);
    let officer_channel = r.optional("discord", "officer_channel", None);
    let admin_channel = r.optional("discord", "admin_channel", None);
    let officer_roles = r.optional("discord", "officer_roles", Vec::new());
    let operator_roles = r.optional("discord", "operator_roles", Vec::new());
    let linked_role = r.optional("discord", "linked_role", None);
    let member_role = r.optional("discord", "member_role", None);
    let rank_roles = r.optional("discord", "rank_roles", RankRoles::default());
    let sync_nicknames = r.optional("discord", "sync_nicknames", false);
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
    match token {
        Some(token) if r.errors.is_empty() => Ok(Config {
            discord: Discord {
                token,
                guild_channel,
                officer_channel,
                admin_channel,
                officer_roles,
                operator_roles,
                linked_role,
                member_role,
                rank_roles,
                sync_nicknames,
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
