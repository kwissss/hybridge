use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io;
use std::num::NonZeroU64;

use reqwest::Url;

use crate::api::LOWEST_BINS;
use crate::bridge::{KEYS, Key, SettingValue, same_prefixes};

mod otel;
mod values;

pub use otel::Otlp;
pub use values::Secret;
use values::Show;
use values::Value;

pub const HEALTH_PORT: u16 = 8080;
const DEFAULT_METRICS_PORT: u16 = 9090;
const DEFAULT_BACKUPS: u32 = 7;

#[derive(Debug)]
pub struct Config {
    pub discord: Discord,
    pub hypixel: Hypixel,
    pub metrics: Metrics,
    // The scheduled backups to keep. It is no panel setting, because the disk belongs to the
    // operator. 0 turns the backups off.
    pub backups: Setting<u32>,
    // Where the lowest BINs come from. It is no panel setting, because only an operator can host
    // the service.
    pub lowest_bins: Setting<Url>,
    // It is no panel setting, because /raw gives each admin full control of the bridge account.
    pub raw_commands: Setting<bool>,
    // The ID of the one webhook whose messages count as those of a member, for live tests.
    pub test_webhook: Setting<Option<NonZeroU64>>,
    pub otlp: Otlp,
    // The settings that /config also changes, each with its value and source.
    pub settings: Vec<(Key, SettingValue, Source)>,
    // The stored settings that this version cannot read, each with its key and its value as the
    // log may show it. Their defaults apply.
    pub unreadable: Vec<(String, String)>,
}

impl Config {
    pub fn setting(&self, key: Key) -> (&SettingValue, &Source) {
        let (_, value, source) = self
            .settings
            .iter()
            .find(|(setting, _, _)| *setting == key)
            .expect("resolve gives every key");
        (value, source)
    }

    // Each setting with its value and source, for the log at start.
    pub fn rows(&self) -> Vec<(String, String, String)> {
        fn row<T: Show>(key: &str, setting: &Setting<T>) -> (String, String, String) {
            (key.into(), setting.value.show(), setting.source.to_string())
        }
        let mut rows = vec![
            row("discord.token", &self.discord.token),
            row("discord.server", &self.discord.server),
            row("discord.admin_users", &self.discord.admin_users),
            row("hypixel.api_key", &self.hypixel.api_key),
            row("hypixel.guild_key", &self.hypixel.guild_key),
            row("metrics.enabled", &self.metrics.enabled),
            row("metrics.port", &self.metrics.port),
            row("backups.keep", &self.backups),
            row("lowest_bins.url", &self.lowest_bins),
            row("debug.raw_commands", &self.raw_commands),
            row("debug.test_webhook", &self.test_webhook),
        ];
        rows.extend_from_slice(self.otlp.rows());
        rows.extend(self.settings.iter().map(|(key, value, source)| {
            (key.name().to_string(), value.show(), source.to_string())
        }));
        rows
    }
}

#[derive(Debug)]
pub struct Hypixel {
    // Of a Personal or Production application.
    pub api_key: Setting<Option<Secret>>,
    // Of the guild owner's Guild application.
    pub guild_key: Setting<Option<Secret>>,
}

#[derive(Debug)]
pub struct Discord {
    pub token: Setting<Secret>,
    // The bridge's Discord server, which wins over the server that /config pinned.
    pub server: Setting<Option<NonZeroU64>>,
    // The members who are admins without an admin role. It is no panel setting, so that no admin can
    // add or remove one on Discord.
    pub admin_users: Setting<Vec<NonZeroU64>>,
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
    // Set with /config and kept in the database.
    Discord,
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Source::Default => f.write_str("default"),
            Source::Env { var } => f.write_str(var),
            Source::SecretFile { var, path } => write!(f, "{var} ({path})"),
            Source::Discord => f.write_str("/config"),
        }
    }
}

impl<T: Value> Value for Option<T> {
    const EXPECTED: &'static str = T::EXPECTED;
    const SECRET: bool = T::SECRET;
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
    SamePrefixes,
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
            ConfigError::SamePrefixes => f.write_str(
                "commands.prefix and soopy.prefix must not be the same while soopy.enabled is true",
            ),
        }
    }
}

impl std::error::Error for ConfigError {}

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
    stored: BTreeMap<String, String>,
    read_file: F,
    known_vars: BTreeSet<String>,
    errors: Vec<ConfigError>,
    unreadable: Vec<(String, String)>,
}

impl<F: Fn(&str) -> io::Result<String>> Resolver<F> {
    fn raw(&mut self, section: &str, key: &str) -> Lookup<String> {
        let var = var_name(section, key);
        let file_var = format!("{var}_FILE");
        self.known_vars.insert(var.clone());
        self.known_vars.insert(file_var.clone());
        match (self.env.get(&var), self.env.get(&file_var)) {
            (None, None) => match self.stored.get(&format!("{section}.{key}")) {
                Some(text) => Lookup::Found(Setting {
                    value: text.clone(),
                    source: Source::Discord,
                }),
                None => Lookup::Unset,
            },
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
            // A stored value that this version cannot read falls back to the default.
            None if raw.source == Source::Discord => {
                let shown = if T::SECRET {
                    "[hidden]".into()
                } else {
                    raw.value
                };
                self.unreadable.push((format!("{section}.{key}"), shown));
                Lookup::Unset
            }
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

    // A panel setting: a variable wins over the database, and a stored value that this
    // version cannot read falls back to the default.
    fn setting(&mut self, key: Key) -> (Key, SettingValue, Source) {
        let (section, field) = key.name().split_once('.').expect("names have a section");
        let default = (key, key.default_value(), Source::Default);
        let raw = match self.raw(section, field) {
            Lookup::Found(raw) => raw,
            Lookup::Unset | Lookup::Failed => return default,
        };
        match key.parse(&raw.value) {
            Ok(value) => (key, value, raw.source),
            Err(_) if raw.source == Source::Discord => {
                self.unreadable.push((key.name().into(), raw.value));
                default
            }
            Err(_) => {
                self.errors.push(ConfigError::Invalid {
                    source: raw.source,
                    expected: key.kind().expected(),
                });
                default
            }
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

// A stored prefix is no error, because an admin can change it only while Hybridge runs.
fn same_prefixes_unstored(settings: &[(Key, SettingValue, Source)]) -> bool {
    let stored = settings.iter().any(|(key, _, source)| {
        matches!(key, Key::Prefix | Key::SoopyPrefix) && *source == Source::Discord
    });
    let value = |key| {
        let setting = settings.iter().find(|(other, _, _)| *other == key);
        setting.map_or_else(|| key.default_value(), |(_, value, _)| value.clone())
    };
    !stored && same_prefixes(value)
}

pub fn resolve(
    env: impl IntoIterator<Item = (OsString, OsString)>,
    stored: &[(String, String)],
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
        stored: stored.iter().cloned().collect(),
        read_file,
        known_vars: BTreeSet::new(),
        errors,
        unreadable: Vec::new(),
    };
    let token = r.required("discord", "token");
    let server = r.optional("discord", "server", None);
    let admin_users = r.optional("discord", "admin_users", Vec::new());
    let settings: Vec<_> = KEYS.into_iter().map(|key| r.setting(key)).collect();
    if same_prefixes_unstored(&settings) {
        r.errors.push(ConfigError::SamePrefixes);
    }
    let hypixel = Hypixel {
        api_key: r.optional("hypixel", "api_key", None),
        guild_key: r.optional("hypixel", "guild_key", None),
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
    let backups = r.optional("backups", "keep", DEFAULT_BACKUPS);
    let lowest_bins = Url::parse(LOWEST_BINS).expect("the default address is a URL");
    let lowest_bins = r.optional("lowest_bins", "url", lowest_bins);
    let raw_commands = r.optional("debug", "raw_commands", false);
    let test_webhook = r.optional("debug", "test_webhook", None);
    let otlp = otel::resolve(&r.env, &mut r.errors);
    for source in r.unknown_sources() {
        r.errors.push(ConfigError::Unknown { source });
    }
    match token {
        Some(token) if r.errors.is_empty() => Ok(Config {
            discord: Discord {
                token,
                server,
                admin_users,
            },
            hypixel,
            metrics,
            backups,
            lowest_bins,
            raw_commands,
            test_webhook,
            otlp,
            settings,
            unreadable: r.unreadable,
        }),
        _ => Err(r.errors),
    }
}

#[cfg(test)]
mod tests;
