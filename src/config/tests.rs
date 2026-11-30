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
const CHANNEL: (&str, &str) = ("HYBRIDGE__DISCORD__GUILD_CHANNEL", "1234567890");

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
            "guild bridge channel from variable",
            &[TOKEN, CHANNEL],
            None,
            &[],
            |c| {
                (
                    c.discord.guild_channel.value.to_string(),
                    c.discord.guild_channel.source.clone(),
                )
            },
            ("1234567890", env_source("HYBRIDGE__DISCORD__GUILD_CHANNEL")),
        ),
        (
            "guild bridge channel from config file",
            &[TOKEN],
            Some("[discord]\nguild_channel = 987654321\n"),
            &[],
            |c| {
                (
                    c.discord.guild_channel.value.to_string(),
                    c.discord.guild_channel.source.clone(),
                )
            },
            ("987654321", file_source("discord.guild_channel")),
        ),
        (
            "no officer bridge channel by default",
            &[TOKEN, CHANNEL],
            None,
            &[],
            |c| {
                (
                    format!("{:?}", c.discord.officer_channel.value),
                    c.discord.officer_channel.source.clone(),
                )
            },
            ("None", Source::Default),
        ),
        (
            "officer bridge channel from variable",
            &[TOKEN, CHANNEL, ("HYBRIDGE__DISCORD__OFFICER_CHANNEL", "55")],
            None,
            &[],
            |c| {
                (
                    format!("{:?}", c.discord.officer_channel.value),
                    c.discord.officer_channel.source.clone(),
                )
            },
            ("Some(55)", env_source("HYBRIDGE__DISCORD__OFFICER_CHANNEL")),
        ),
        (
            "officer bridge channel from config file",
            &[TOKEN, CHANNEL],
            Some("[discord]\nofficer_channel = 66\n"),
            &[],
            |c| {
                (
                    format!("{:?}", c.discord.officer_channel.value),
                    c.discord.officer_channel.source.clone(),
                )
            },
            ("Some(66)", file_source("discord.officer_channel")),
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
        row("discord.guild_channel"),
        Some(("1234567890", "HYBRIDGE__DISCORD__GUILD_CHANNEL"))
    );
    assert_eq!(row("metrics.port"), Some(("9090", "default")));
    assert_eq!(row("commands.prefix"), Some(("!", "default")));
    assert_eq!(row("discord.officer_channel"), Some(("none", "default")));
    assert_eq!(row("relay.link_encoder"), Some(("pridge", "default")));
    assert_eq!(row("relay.blocked_words"), Some(("none", "default")));
    assert_eq!(row("hypixel.api_key"), Some(("none", "default")));
    assert_eq!(row("discord.rank_roles"), Some(("none", "default")));
    assert_eq!(rows.len(), 18);
    assert!(!format!("{rows:?}").contains("t0ken"));
}

#[test]
fn the_hypixel_api_key_is_optional_and_hidden() {
    let config = run(&[TOKEN, CHANNEL], None, &[]).unwrap();
    assert!(config.hypixel.api_key.value.is_none());
    let key = ("HYBRIDGE__HYPIXEL__API_KEY", "k3y-value");
    let config = run(&[TOKEN, CHANNEL, key], None, &[]).unwrap();
    assert_eq!(
        config.hypixel.api_key.value.as_ref().map(Secret::expose),
        Some("k3y-value")
    );
    let rows = config.rows();
    assert!(rows.contains(&(
        "hypixel.api_key".into(),
        "[hidden]".into(),
        "HYBRIDGE__HYPIXEL__API_KEY".into()
    )));
    assert!(!format!("{rows:?} {config:?}").contains("k3y-value"));
}

#[test]
fn rows_show_values_as_they_are_written() {
    let env = [
        TOKEN,
        CHANNEL,
        ("HYBRIDGE__DISCORD__OFFICER_CHANNEL", "55"),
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
    assert_eq!(value("discord.officer_channel"), "55");
    assert_eq!(value("relay.blocked_words"), "bad, worse");
    assert_eq!(value("discord.operator_roles"), "7, 8");
    assert_eq!(value("relay.link_encoder"), "none");
    assert_eq!(value("guild_activity.enabled"), "true");
}

#[test]
fn guild_activity_channel() {
    let cases = [
        (
            "guild bridge channel by default",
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
    assert_eq!(config.discord.officer_channel.source, Source::Default);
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
            OsString::from("HYBRIDGE__DISCORD__GUILD_CHANNEL"),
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
            "missing guild bridge channel",
            &[TOKEN],
            None,
            &[],
            &[ConfigError::Missing {
                var: "HYBRIDGE__DISCORD__GUILD_CHANNEL".into(),
            }],
        ),
        (
            "guild bridge channel that is not an ID",
            &[TOKEN, ("HYBRIDGE__DISCORD__GUILD_CHANNEL", "general")],
            None,
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__DISCORD__GUILD_CHANNEL"),
                expected: "a Discord channel ID",
            }],
        ),
        (
            "officer bridge channel that is not an ID",
            &[
                TOKEN,
                CHANNEL,
                ("HYBRIDGE__DISCORD__OFFICER_CHANNEL", "officers"),
            ],
            None,
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__DISCORD__OFFICER_CHANNEL"),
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
            "guild bridge channel zero",
            &[TOKEN, ("HYBRIDGE__DISCORD__GUILD_CHANNEL", "0")],
            None,
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__DISCORD__GUILD_CHANNEL"),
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

#[test]
fn rank_roles_come_from_a_table_or_a_list() {
    let roles = |pairs: &[(&str, u64)]| {
        RankRoles(
            pairs
                .iter()
                .map(|&(rank, role)| (rank.to_string(), NonZeroU64::new(role).unwrap()))
                .collect(),
        )
    };
    let file = "[discord]\nrank_roles = { Officer = 11, Member = 12 }\n";
    let config = run(&[TOKEN, CHANNEL], Some(file), &[]).unwrap();
    assert_eq!(
        config.discord.rank_roles.value,
        roles(&[("Member", 12), ("Officer", 11)])
    );
    let variable = (
        "HYBRIDGE__DISCORD__RANK_ROLES",
        "Officer=11, Guild Master=13",
    );
    let config = run(&[TOKEN, CHANNEL, variable], None, &[]).unwrap();
    assert_eq!(
        config.discord.rank_roles.value,
        roles(&[("Officer", 11), ("Guild Master", 13)])
    );
    let broken = ("HYBRIDGE__DISCORD__RANK_ROLES", "Officer");
    assert!(run(&[TOKEN, CHANNEL, broken], None, &[]).is_err());
}
