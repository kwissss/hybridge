use std::collections::{BTreeMap, BTreeSet};
use std::io;

pub const HEALTH_PORT: u16 = 8080;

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
    File { var: String, path: String },
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Source::Default => f.write_str("default"),
            Source::Env { var } => f.write_str(var),
            Source::File { var, path } => write!(f, "{var} ({path})"),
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

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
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
        var: String,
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
        var: String,
    },
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Missing { var } => write!(f, "{var} is required"),
            ConfigError::Invalid { var, expected } => write!(f, "{var} must be {expected}"),
            ConfigError::Conflict { var, file_var } => {
                write!(f, "set {var} or {file_var}, not both")
            }
            ConfigError::Unreadable { var, path, reason } => {
                write!(f, "{var}: cannot read {path}: {reason}")
            }
            ConfigError::Unknown { var } => write!(f, "{var} is not a known setting"),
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
    known: BTreeSet<String>,
    errors: Vec<ConfigError>,
}

impl<F: Fn(&str) -> io::Result<String>> Resolver<F> {
    fn raw(&mut self, section: &str, key: &str) -> Lookup<String> {
        let var = var_name(section, key);
        let file_var = format!("{var}_FILE");
        self.known.insert(var.clone());
        self.known.insert(file_var.clone());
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
                    source: Source::File {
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
                let var = match raw.source {
                    Source::Env { var } | Source::File { var, .. } => var,
                    Source::Default => unreachable!("raw values never come from defaults"),
                };
                self.errors.push(ConfigError::Invalid {
                    var,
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
}

pub fn resolve(
    env: impl IntoIterator<Item = (String, String)>,
    read_file: impl Fn(&str) -> io::Result<String>,
) -> Result<Config, Vec<ConfigError>> {
    let mut r = Resolver {
        env: env.into_iter().collect(),
        read_file,
        known: BTreeSet::new(),
        errors: Vec::new(),
    };
    let token = r.required("discord", "token");
    let metrics = Metrics {
        enabled: r.optional("metrics", "enabled", true),
        port: r.optional("metrics", "port", 9090),
    };
    if metrics.port.value == HEALTH_PORT {
        r.errors.push(ConfigError::Invalid {
            var: var_name("metrics", "port"),
            expected: "a port other than 8080, which the health endpoints use",
        });
    }
    for var in r.env.keys() {
        if var.starts_with("HYBRIDGE__") && !r.known.contains(var) {
            r.errors.push(ConfigError::Unknown { var: var.clone() });
        }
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

    fn run(env: &[(&str, &str)], files: &[(&str, &str)]) -> Result<Config, Vec<ConfigError>> {
        let files: HashMap<String, String> = files
            .iter()
            .map(|(path, text)| (path.to_string(), text.to_string()))
            .collect();
        resolve(
            env.iter().map(|(k, v)| (k.to_string(), v.to_string())),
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

    #[test]
    fn values_and_sources() {
        type Case<'a> = (
            &'a str,
            &'a [(&'a str, &'a str)],
            &'a [(&'a str, &'a str)],
            fn(&Config) -> (String, Source),
            (&'a str, Source),
        );
        let cases: &[Case] = &[
            (
                "token from variable",
                &[TOKEN],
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
                &[("/run/secrets/token", "s3cret\n")],
                |c| {
                    (
                        c.discord.token.value.expose().into(),
                        c.discord.token.source.clone(),
                    )
                },
                (
                    "s3cret",
                    Source::File {
                        var: "HYBRIDGE__DISCORD__TOKEN_FILE".into(),
                        path: "/run/secrets/token".into(),
                    },
                ),
            ),
        ];
        for (name, env, files, pick, (value, source)) in cases {
            let config = run(env, files).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(pick(&config), (value.to_string(), source.clone()), "{name}");
        }
    }

    #[test]
    fn secrets_are_hidden() {
        let config = run(&[TOKEN], &[]).unwrap();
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
                    var: "HYBRIDGE__METRICS__PORT".into(),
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
                    var: "HYBRIDGE__METRICS__PROT".into(),
                },
                "HYBRIDGE__METRICS__PROT is not a known setting",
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
            &'a [(&'a str, &'a str)],
            &'a [ConfigError],
        );
        let cases: &[Case] = &[
            (
                "missing token",
                &[],
                &[],
                &[ConfigError::Missing {
                    var: "HYBRIDGE__DISCORD__TOKEN".into(),
                }],
            ),
            (
                "empty token",
                &[("HYBRIDGE__DISCORD__TOKEN", "")],
                &[],
                &[ConfigError::Invalid {
                    var: "HYBRIDGE__DISCORD__TOKEN".into(),
                    expected: "a value that is not empty",
                }],
            ),
            (
                "all errors at once",
                &[
                    ("HYBRIDGE__METRICS__ENABLED", "yes"),
                    ("HYBRIDGE__METRICS__PORT", "70000"),
                ],
                &[],
                &[
                    ConfigError::Missing {
                        var: "HYBRIDGE__DISCORD__TOKEN".into(),
                    },
                    ConfigError::Invalid {
                        var: "HYBRIDGE__METRICS__ENABLED".into(),
                        expected: "true or false",
                    },
                    ConfigError::Invalid {
                        var: "HYBRIDGE__METRICS__PORT".into(),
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
                &[("/run/secrets/token", "s3cret")],
                &[ConfigError::Conflict {
                    var: "HYBRIDGE__DISCORD__TOKEN".into(),
                    file_var: "HYBRIDGE__DISCORD__TOKEN_FILE".into(),
                }],
            ),
            (
                "unreadable secret file",
                &[("HYBRIDGE__DISCORD__TOKEN_FILE", "/run/secrets/nope")],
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
                &[],
                &[ConfigError::Invalid {
                    var: "HYBRIDGE__METRICS__PORT".into(),
                    expected: "a port number from 1 to 65535",
                }],
            ),
            (
                "metrics port taken by the health endpoints",
                &[TOKEN, ("HYBRIDGE__METRICS__PORT", "8080")],
                &[],
                &[ConfigError::Invalid {
                    var: "HYBRIDGE__METRICS__PORT".into(),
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
                &[],
                &[ConfigError::Unknown {
                    var: "HYBRIDGE__METRICS__PROT".into(),
                }],
            ),
        ];
        for (name, env, files, expected) in cases {
            assert_eq!(run(env, files).unwrap_err(), *expected, "{name}");
        }
    }
}
