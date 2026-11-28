use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io;

pub const HEALTH_PORT: u16 = 8080;
pub const CONFIG_FILE: &str = "/config/config.toml";

pub const DEFAULT_FILE: &str = r##"# Hybridge configuration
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

[metrics]
# Serve Prometheus metrics on their own port.
# enabled = true
# The metrics port. The health endpoints use port 8080.
# port = 9090
"##;

#[derive(Debug)]
pub struct Config {
    pub discord: Discord,
    pub metrics: Metrics,
}

#[derive(Debug)]
pub struct Discord {
    pub token: Setting<Secret>,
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

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Source::Default => f.write_str("default"),
            Source::Env { var } => f.write_str(var),
            Source::SecretFile { var, path } => write!(f, "{var} ({path})"),
            Source::ConfigFile { key } => write!(f, "{key} in {CONFIG_FILE}"),
        }
    }
}

#[allow(dead_code, reason = "the Discord adapter reads the token")]
pub struct Secret(String);

impl Secret {
    #[allow(dead_code, reason = "the Discord adapter reads the token")]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[hidden]")
    }
}

trait Value: Sized {
    const EXPECTED: &'static str;
    fn parse(text: &str) -> Option<Self>;
}

impl Value for Secret {
    const EXPECTED: &'static str = "a value that is not empty";
    fn parse(text: &str) -> Option<Self> {
        (!text.is_empty()).then(|| Secret(text.to_string()))
    }
}

impl Value for bool {
    const EXPECTED: &'static str = "true or false";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl Value for u16 {
    const EXPECTED: &'static str = "a port number from 1 to 65535";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok().filter(|&port| port != 0)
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
        name: String,
    },
    Syntax {
        line: usize,
        reason: String,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Missing { var } => write!(f, "{var} is required"),
            ConfigError::Invalid { source, expected } => write!(f, "{source} must be {expected}"),
            ConfigError::Conflict { var, file_var } => {
                write!(f, "set {var} or {file_var}, not both")
            }
            ConfigError::Unreadable { var, path, reason } => {
                write!(f, "{var}: cannot read {path}: {reason}")
            }
            ConfigError::Unknown { name } => write!(f, "{name} is not a known setting"),
            ConfigError::Syntax { line, reason } => {
                write!(f, "{CONFIG_FILE}, line {line}: {reason}")
            }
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

// Arrays and tables become empty text, which no setting accepts.
fn value_text(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => text.clone(),
        toml::Value::Integer(number) => number.to_string(),
        toml::Value::Float(number) => number.to_string(),
        toml::Value::Boolean(flag) => flag.to_string(),
        toml::Value::Datetime(datetime) => datetime.to_string(),
        toml::Value::Array(_) | toml::Value::Table(_) => String::new(),
    }
}

struct Resolver<F> {
    env: BTreeMap<String, String>,
    file: toml::Table,
    read_file: F,
    known: BTreeSet<String>,
    errors: Vec<ConfigError>,
}

impl<F: Fn(&str) -> io::Result<String>> Resolver<F> {
    fn raw(&mut self, section: &str, key: &str) -> Lookup<String> {
        let var = var_name(section, key);
        let file_var = format!("{var}_FILE");
        self.known.insert(var.clone());
        self.known.insert(file_var.clone());
        self.known.insert(format!("{section}.{key}"));
        match (self.env.get(&var), self.env.get(&file_var)) {
            (None, None) => match self.file.get(section).and_then(|table| table.get(key)) {
                None => Lookup::Unset,
                Some(value) => Lookup::Found(Setting {
                    value: value_text(value),
                    source: Source::ConfigFile {
                        key: format!("{section}.{key}"),
                    },
                }),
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

    fn unknown_names(&self) -> Vec<String> {
        let vars = self
            .env
            .keys()
            .filter(|var| var.starts_with("HYBRIDGE__") && !self.known.contains(*var))
            .cloned();
        let keys = self.file.iter().flat_map(|(section, value)| match value {
            toml::Value::Table(table) => table
                .keys()
                .map(|key| format!("{section}.{key}"))
                .filter(|name| !self.known.contains(name))
                .collect(),
            _ => vec![section.clone()],
        });
        vars.chain(keys.map(|name| format!("{name} in {CONFIG_FILE}")))
            .collect()
    }
}

pub fn resolve(
    env: impl IntoIterator<Item = (String, String)>,
    config_file: Option<&str>,
    read_file: impl Fn(&str) -> io::Result<String>,
) -> Result<Config, Vec<ConfigError>> {
    let mut errors = Vec::new();
    let file = match config_file.map(str::parse::<toml::Table>) {
        None => toml::Table::new(),
        Some(Ok(table)) => table,
        Some(Err(error)) => {
            let text = config_file.unwrap_or_default();
            let start = error.span().map_or(0, |span| span.start);
            errors.push(ConfigError::Syntax {
                line: text[..start].matches('\n').count() + 1,
                reason: error.message().to_string(),
            });
            toml::Table::new()
        }
    };
    let mut r = Resolver {
        env: env.into_iter().collect(),
        file,
        read_file,
        known: BTreeSet::new(),
        errors,
    };
    let token = r.required("discord", "token");
    let metrics = Metrics {
        enabled: r.optional("metrics", "enabled", true),
        port: r.optional("metrics", "port", 9090),
    };
    if metrics.port.value == HEALTH_PORT {
        r.errors.push(ConfigError::Invalid {
            source: metrics.port.source.clone(),
            expected: "a port other than 8080, which the health endpoints use",
        });
    }
    for name in r.unknown_names() {
        r.errors.push(ConfigError::Unknown { name });
    }
    match token {
        Some(token) if r.errors.is_empty() => Ok(Config {
            discord: Discord { token },
            metrics,
        }),
        _ => Err(r.errors),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io;

    fn resolve_with(
        env: &[(&str, &str)],
        config_file: Option<&str>,
        files: &[(&str, &str)],
    ) -> Result<Config, Vec<ConfigError>> {
        let files: HashMap<String, String> = files
            .iter()
            .map(|(path, text)| (path.to_string(), text.to_string()))
            .collect();
        resolve(
            env.iter().map(|(k, v)| (k.to_string(), v.to_string())),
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
                &[TOKEN],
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
                &[TOKEN],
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
                &[TOKEN],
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
                &[TOKEN, ("HYBRIDGE__METRICS__PORT", "9100")],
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
                &[TOKEN, ("HYBRIDGE__METRICS__ENABLED", "false")],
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
                &[("HYBRIDGE__DISCORD__TOKEN_FILE", "/run/secrets/token")],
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
                &[TOKEN],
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
                &[],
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
                &[TOKEN, ("HYBRIDGE__METRICS__ENABLED", "true")],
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
                &[("HYBRIDGE__DISCORD__TOKEN_FILE", "/run/secrets/token")],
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
        ];
        for (name, env, config_file, files, pick, (value, source)) in cases {
            let config =
                resolve_with(env, *config_file, files).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(pick(&config), (value.to_string(), source.clone()), "{name}");
        }
    }

    #[test]
    fn syntax_error_names_the_line() {
        let errors = resolve_with(&[TOKEN], Some("[metrics]\nport = = 1\n"), &[]).unwrap_err();
        assert!(
            matches!(errors.as_slice(), [ConfigError::Syntax { line: 2, .. }]),
            "{errors:?}"
        );
    }

    #[test]
    fn default_file_changes_nothing() {
        let config = resolve_with(&[TOKEN], Some(DEFAULT_FILE), &[]).unwrap();
        assert_eq!(config.metrics.enabled.source, Source::Default);
        assert_eq!(config.metrics.port.source, Source::Default);
        assert!(DEFAULT_FILE.contains("# token = "), "{DEFAULT_FILE}");
        assert!(DEFAULT_FILE.contains("# port = 9090"), "{DEFAULT_FILE}");
    }

    #[test]
    fn secrets_are_hidden() {
        let config = resolve_with(&[TOKEN], None, &[]).unwrap();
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
                    name: "HYBRIDGE__METRICS__PROT".into(),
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
                &[],
                None,
                &[],
                &[ConfigError::Missing {
                    var: "HYBRIDGE__DISCORD__TOKEN".into(),
                }],
            ),
            (
                "empty token",
                &[("HYBRIDGE__DISCORD__TOKEN", "")],
                None,
                &[],
                &[ConfigError::Invalid {
                    source: env_source("HYBRIDGE__DISCORD__TOKEN"),
                    expected: "a value that is not empty",
                }],
            ),
            (
                "all errors at once",
                &[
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
                &[("HYBRIDGE__DISCORD__TOKEN_FILE", "/run/secrets/nope")],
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
                &[TOKEN, ("HYBRIDGE__METRICS__PORT", "0")],
                None,
                &[],
                &[ConfigError::Invalid {
                    source: env_source("HYBRIDGE__METRICS__PORT"),
                    expected: "a port number from 1 to 65535",
                }],
            ),
            (
                "metrics port taken by the health endpoints",
                &[TOKEN, ("HYBRIDGE__METRICS__PORT", "8080")],
                None,
                &[],
                &[ConfigError::Invalid {
                    source: env_source("HYBRIDGE__METRICS__PORT"),
                    expected: "a port other than 8080, which the health endpoints use",
                }],
            ),
            (
                "unknown variable",
                &[
                    TOKEN,
                    ("HYBRIDGE__METRICS__PROT", "9100"),
                    ("HYBRIDGE_SERVICE_HOST", "10.0.0.1"),
                ],
                None,
                &[],
                &[ConfigError::Unknown {
                    name: "HYBRIDGE__METRICS__PROT".into(),
                }],
            ),
            (
                "wrong type in config file",
                &[TOKEN],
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
                &[TOKEN],
                Some("token = \"x\"\n[metrics]\nprot = 9100\n[relay]\nchannel = 1\n"),
                &[],
                &[
                    ConfigError::Unknown {
                        name: "metrics.prot in /config/config.toml".into(),
                    },
                    ConfigError::Unknown {
                        name: "relay.channel in /config/config.toml".into(),
                    },
                    ConfigError::Unknown {
                        name: "token in /config/config.toml".into(),
                    },
                ],
            ),
        ];
        for (name, env, config_file, files, expected) in cases {
            assert_eq!(
                resolve_with(env, *config_file, files).unwrap_err(),
                *expected,
                "{name}"
            );
        }
    }
}
