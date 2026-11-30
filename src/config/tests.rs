use super::*;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::OsStringExt;

fn run(env: &[(&str, &str)], files: &[(&str, &str)]) -> Result<Config, Vec<ConfigError>> {
    let files: HashMap<String, String> = files
        .iter()
        .map(|(path, text)| (path.to_string(), text.to_string()))
        .collect();
    resolve(
        env.iter()
            .map(|(k, v)| (OsString::from(k), OsString::from(v))),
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
            &[TOKEN, CHANNEL],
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
            "guild bridge channel from variable",
            &[TOKEN, CHANNEL],
            &[],
            |c| {
                (
                    format!("{:?}", c.discord.guild_channel.value),
                    c.discord.guild_channel.source.clone(),
                )
            },
            (
                "Some(1234567890)",
                env_source("HYBRIDGE__DISCORD__GUILD_CHANNEL"),
            ),
        ),
        (
            "no guild bridge channel by default",
            &[TOKEN],
            &[],
            |c| {
                (
                    format!("{:?}", c.discord.guild_channel.value),
                    c.discord.guild_channel.source.clone(),
                )
            },
            ("None", Source::Default),
        ),
        (
            "no officer bridge channel by default",
            &[TOKEN, CHANNEL],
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
            "pridge link encoder by default",
            &[TOKEN, CHANNEL],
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
            "no admin channel by default",
            &[TOKEN, CHANNEL],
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
            "guild activity on by default",
            &[TOKEN, CHANNEL],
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
            "command prefix by default",
            &[TOKEN, CHANNEL],
            &[],
            |c| {
                (
                    c.commands.prefix.value.clone(),
                    c.commands.prefix.source.clone(),
                )
            },
            ("!", Source::Default),
        ),
    ];
    for (name, env, files, pick, (value, source)) in cases {
        let config = run(env, files).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(pick(&config), (value.to_string(), source.clone()), "{name}");
    }
}

#[test]
fn rows_show_values_and_sources_without_secrets() {
    let config = run(&[TOKEN, CHANNEL], &[]).unwrap();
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
    let config = run(&[TOKEN, CHANNEL], &[]).unwrap();
    assert!(config.hypixel.api_key.value.is_none());
    let key = ("HYBRIDGE__HYPIXEL__API_KEY", "k3y-value");
    let config = run(&[TOKEN, CHANNEL, key], &[]).unwrap();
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
    let rows = run(&env, &[]).unwrap().rows();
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
        let config = run(env, &[]).unwrap();
        assert_eq!(
            config.guild_activity_channel(),
            expected.map(|id| NonZeroU64::new(id).unwrap()),
            "{name}"
        );
    }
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
    let errors = resolve(env, |_| unreachable!()).unwrap_err();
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
    let config = run(&[TOKEN, CHANNEL], &[]).unwrap();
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
            ConfigError::HealthPortTaken {
                source: env_source("HYBRIDGE__METRICS__PORT"),
            },
            "HYBRIDGE__METRICS__PORT must not be 8080, which the health endpoints use",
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
        &'a [(&'a str, &'a str)],
        &'a [ConfigError],
    );
    let cases: &[Case] = &[
        (
            "missing token",
            &[CHANNEL],
            &[],
            &[ConfigError::Missing {
                var: "HYBRIDGE__DISCORD__TOKEN".into(),
            }],
        ),
        (
            "empty token",
            &[CHANNEL, ("HYBRIDGE__DISCORD__TOKEN", "")],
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
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__METRICS__PORT"),
                expected: "a port number from 1 to 65535",
            }],
        ),
        (
            "metrics port taken by the health endpoints",
            &[TOKEN, CHANNEL, ("HYBRIDGE__METRICS__PORT", "8080")],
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
            &[],
            &[ConfigError::Unknown {
                source: env_source("HYBRIDGE__METRICS__PROT"),
            }],
        ),
        (
            "guild bridge channel that is not an ID",
            &[TOKEN, ("HYBRIDGE__DISCORD__GUILD_CHANNEL", "general")],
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
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__DISCORD__OFFICER_CHANNEL"),
                expected: "a Discord channel ID",
            }],
        ),
        (
            "unknown link encoder",
            &[TOKEN, CHANNEL, ("HYBRIDGE__RELAY__LINK_ENCODER", "stuf")],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__RELAY__LINK_ENCODER"),
                expected: "pridge or none",
            }],
        ),
        (
            "role that is not an ID",
            &[
                TOKEN,
                CHANNEL,
                ("HYBRIDGE__DISCORD__OPERATOR_ROLES", "11,admins"),
            ],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__DISCORD__OPERATOR_ROLES"),
                expected: "a list of Discord role IDs",
            }],
        ),
        (
            "empty command prefix",
            &[TOKEN, CHANNEL, ("HYBRIDGE__COMMANDS__PREFIX", "")],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__COMMANDS__PREFIX"),
                expected: "a string that is not empty",
            }],
        ),
        (
            "guild bridge channel zero",
            &[TOKEN, ("HYBRIDGE__DISCORD__GUILD_CHANNEL", "0")],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__DISCORD__GUILD_CHANNEL"),
                expected: "a Discord channel ID",
            }],
        ),
    ];
    for (name, env, files, expected) in cases {
        assert_eq!(run(env, files).unwrap_err(), *expected, "{name}");
    }
}

#[test]
fn rank_roles_come_from_a_list() {
    let roles = |pairs: &[(&str, u64)]| {
        RankRoles(
            pairs
                .iter()
                .map(|&(rank, role)| (rank.to_string(), NonZeroU64::new(role).unwrap()))
                .collect(),
        )
    };
    let variable = (
        "HYBRIDGE__DISCORD__RANK_ROLES",
        "Officer=11, Guild Master=13",
    );
    let config = run(&[TOKEN, CHANNEL, variable], &[]).unwrap();
    assert_eq!(
        config.discord.rank_roles.value,
        roles(&[("Officer", 11), ("Guild Master", 13)])
    );
    let broken = ("HYBRIDGE__DISCORD__RANK_ROLES", "Officer");
    assert!(run(&[TOKEN, CHANNEL, broken], &[]).is_err());
}
