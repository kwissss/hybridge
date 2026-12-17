use super::*;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io;
use std::num::NonZeroU64;
use std::os::unix::ffi::OsStringExt;

fn run(env: &[(&str, &str)], files: &[(&str, &str)]) -> Result<Config, Vec<ConfigError>> {
    let files: HashMap<String, String> = files
        .iter()
        .map(|(path, text)| (path.to_string(), text.to_string()))
        .collect();
    resolve(
        env.iter()
            .map(|(k, v)| (OsString::from(k), OsString::from(v))),
        &[],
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
const ENDPOINT: (&str, &str) = ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://collector:4318");

// A panel setting as the start log shows it, with its source.
fn shown(config: &Config, key: Key) -> (String, Source) {
    let (value, source) = config.setting(key);
    (value.show(), source.clone())
}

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
            "guild channel from variable",
            &[TOKEN, CHANNEL],
            &[],
            |c| shown(c, Key::GuildChannel),
            ("1234567890", env_source("HYBRIDGE__DISCORD__GUILD_CHANNEL")),
        ),
        (
            "no guild channel by default",
            &[TOKEN],
            &[],
            |c| shown(c, Key::GuildChannel),
            ("none", Source::Default),
        ),
        (
            "no officer channel by default",
            &[TOKEN, CHANNEL],
            &[],
            |c| shown(c, Key::OfficerChannel),
            ("none", Source::Default),
        ),
        (
            "officer channel from variable",
            &[TOKEN, CHANNEL, ("HYBRIDGE__DISCORD__OFFICER_CHANNEL", "55")],
            &[],
            |c| shown(c, Key::OfficerChannel),
            ("55", env_source("HYBRIDGE__DISCORD__OFFICER_CHANNEL")),
        ),
        (
            "pridge link encoder by default",
            &[TOKEN, CHANNEL],
            &[],
            |c| shown(c, Key::LinkEncoder),
            ("pridge", Source::Default),
        ),
        (
            "link encoder none from variable",
            &[TOKEN, CHANNEL, ("HYBRIDGE__RELAY__LINK_ENCODER", "none")],
            &[],
            |c| shown(c, Key::LinkEncoder),
            ("none", env_source("HYBRIDGE__RELAY__LINK_ENCODER")),
        ),
        (
            "no log channel by default",
            &[TOKEN, CHANNEL],
            &[],
            |c| shown(c, Key::LogChannel),
            ("none", Source::Default),
        ),
        (
            "log channel from variable",
            &[TOKEN, CHANNEL, ("HYBRIDGE__DISCORD__LOG_CHANNEL", "77")],
            &[],
            |c| shown(c, Key::LogChannel),
            ("77", env_source("HYBRIDGE__DISCORD__LOG_CHANNEL")),
        ),
        (
            "no filtered words by default",
            &[TOKEN, CHANNEL],
            &[],
            |c| shown(c, Key::FilteredWords),
            ("none", Source::Default),
        ),
        (
            "filtered words from variable, comma-separated",
            &[
                TOKEN,
                CHANNEL,
                ("HYBRIDGE__RELAY__FILTERED_WORDS", "bad, very bad ,,worse"),
            ],
            &[],
            |c| shown(c, Key::FilteredWords),
            (
                "bad, very bad, worse",
                env_source("HYBRIDGE__RELAY__FILTERED_WORDS"),
            ),
        ),
        (
            "guild notifications on by default",
            &[TOKEN, CHANNEL],
            &[],
            |c| shown(c, Key::Notifications),
            ("true", Source::Default),
        ),
        (
            "guild notifications channel from variable",
            &[
                TOKEN,
                CHANNEL,
                ("HYBRIDGE__GUILD_NOTIFICATIONS__CHANNEL", "88"),
            ],
            &[],
            |c| shown(c, Key::NotificationChannel),
            ("88", env_source("HYBRIDGE__GUILD_NOTIFICATIONS__CHANNEL")),
        ),
        (
            "no admin roles by default",
            &[TOKEN, CHANNEL],
            &[],
            |c| shown(c, Key::AdminRoles),
            ("none", Source::Default),
        ),
        (
            "officer roles from variable",
            &[
                TOKEN,
                CHANNEL,
                ("HYBRIDGE__DISCORD__OFFICER_ROLES", "11, 12"),
            ],
            &[],
            |c| shown(c, Key::OfficerRoles),
            ("11, 12", env_source("HYBRIDGE__DISCORD__OFFICER_ROLES")),
        ),
        (
            "command prefix by default",
            &[TOKEN, CHANNEL],
            &[],
            |c| shown(c, Key::Prefix),
            ("!", Source::Default),
        ),
        (
            "minimum SkyBlock level from variable",
            &[TOKEN, CHANNEL, ("HYBRIDGE__JOINING__MIN_LEVEL", "100")],
            &[],
            |c| shown(c, Key::MinLevel),
            ("100", env_source("HYBRIDGE__JOINING__MIN_LEVEL")),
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
    assert_eq!(row("relay.filtered_words"), Some(("none", "default")));
    assert_eq!(row("hypixel.api_key"), Some(("none", "default")));
    assert_eq!(row("discord.rank_roles"), Some(("none", "default")));
    assert_eq!(row("discord.auto_link"), Some(("true", "default")));
    assert_eq!(
        row("otel.exporter_otlp_endpoint"),
        Some(("none", "default"))
    );
    assert_eq!(
        row("otel.exporter_otlp_protocol"),
        Some(("http/protobuf", "default"))
    );
    assert_eq!(row("otel.service_name"), Some(("hybridge", "default")));
    assert_eq!(row("otel.logs_exporter"), Some(("otlp", "default")));
    assert_eq!(rows.len(), 28);
    assert!(!format!("{rows:?}").contains("t0ken"));
}

#[test]
fn otel_variables_that_hybridge_reads_take_their_standard_values() {
    let cases = [
        (
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "https://collector.example:4318",
        ),
        (
            "OTEL_EXPORTER_OTLP_METRICS_ENDPOINT",
            "http://mimir/otlp/v1/metrics",
        ),
        ("OTEL_EXPORTER_OTLP_LOGS_PROTOCOL", "HTTP/protobuf"),
        ("OTEL_TRACES_EXPORTER", "None"),
    ];
    for (var, value) in cases {
        run(&[TOKEN, CHANNEL, (var, value)], &[]).unwrap_or_else(|e| panic!("{var}: {e:?}"));
    }
}

#[test]
fn a_wrong_otel_variable_that_hybridge_reads_stops_the_start() {
    let cases = [
        (
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "collector:4318",
            "an http or https URL",
        ),
        (
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "grpc://collector:4317",
            "an http or https URL",
        ),
        (
            "OTEL_EXPORTER_OTLP_LOGS_ENDPOINT",
            "http://",
            "an http or https URL",
        ),
        (
            "OTEL_EXPORTER_OTLP_METRICS_PROTOCOL",
            "grpc",
            "http/protobuf",
        ),
        ("OTEL_LOGS_EXPORTER", "console", "otlp or none"),
    ];
    for (var, value, expected) in cases {
        let errors = run(&[TOKEN, CHANNEL, (var, value)], &[]).unwrap_err();
        assert_eq!(
            errors,
            [ConfigError::Invalid {
                source: env_source(var),
                expected,
            }],
            "{var}={value}"
        );
    }
}

// The SDK reads these itself and warns about a value that it skips.
#[test]
fn other_otel_variables_go_to_the_sdk_unchecked() {
    let config = run(
        &[
            TOKEN,
            CHANNEL,
            ("OTEL_TRACES_SAMPLER", "not_a_sampler"),
            ("OTEL_BSP_SCHEDULE_DELAY", "soon"),
        ],
        &[],
    )
    .unwrap();
    let rows = config.rows();
    assert!(rows.contains(&(
        "otel.traces_sampler".into(),
        "not_a_sampler".into(),
        "OTEL_TRACES_SAMPLER".into()
    )));
}

#[test]
fn rows_show_the_otel_variables_that_are_set_without_headers() {
    let config = run(
        &[
            TOKEN,
            CHANNEL,
            ENDPOINT,
            ("OTEL_EXPORTER_OTLP_HEADERS", "Authorization=Bearer s3cret"),
            ("OTEL_EXPORTER_OTLP_TRACES_TIMEOUT", "2500"),
            ("OTEL_BSP_SCHEDULE_DELAY", ""),
        ],
        &[],
    )
    .unwrap();
    let rows = config.rows();
    let row = |key: &str| {
        rows.iter()
            .find(|row| row.0 == key)
            .map(|(_, value, source)| (value.as_str(), source.as_str()))
    };
    assert_eq!(
        row("otel.exporter_otlp_endpoint"),
        Some(("http://collector:4318", "OTEL_EXPORTER_OTLP_ENDPOINT"))
    );
    assert_eq!(
        row("otel.exporter_otlp_headers"),
        Some(("[hidden]", "OTEL_EXPORTER_OTLP_HEADERS"))
    );
    assert_eq!(
        row("otel.exporter_otlp_traces_timeout"),
        Some(("2500", "OTEL_EXPORTER_OTLP_TRACES_TIMEOUT"))
    );
    assert_eq!(row("otel.bsp_schedule_delay"), None);
    assert_eq!(rows.len(), 30);
    assert!(!format!("{rows:?}").contains("s3cret"));
}

#[test]
fn otlp_exports_a_signal_with_an_endpoint_unless_its_exporter_is_none() {
    type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], [bool; 3]);
    let cases: &[Case] = &[
        ("no endpoint", &[TOKEN, CHANNEL], [false; 3]),
        (
            "empty endpoint counts as unset",
            &[TOKEN, CHANNEL, ("OTEL_EXPORTER_OTLP_ENDPOINT", "")],
            [false; 3],
        ),
        ("endpoint", &[TOKEN, CHANNEL, ENDPOINT], [true; 3]),
        (
            "logs turned off",
            &[TOKEN, CHANNEL, ENDPOINT, ("OTEL_LOGS_EXPORTER", "none")],
            [true, true, false],
        ),
        (
            "exporter without endpoint",
            &[TOKEN, CHANNEL, ("OTEL_TRACES_EXPORTER", "otlp")],
            [false; 3],
        ),
        (
            "an endpoint for traces only",
            &[
                TOKEN,
                CHANNEL,
                (
                    "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
                    "http://tempo:4318/v1/traces",
                ),
            ],
            [true, false, false],
        ),
        (
            "exporter names in any case",
            &[
                TOKEN,
                CHANNEL,
                ENDPOINT,
                ("OTEL_TRACES_EXPORTER", "OTLP"),
                ("OTEL_METRICS_EXPORTER", "None"),
            ],
            [true, false, true],
        ),
        (
            "the one protocol named",
            &[
                TOKEN,
                CHANNEL,
                ENDPOINT,
                ("OTEL_EXPORTER_OTLP_PROTOCOL", "HTTP/Protobuf"),
            ],
            [true; 3],
        ),
    ];
    for (name, env, expected) in cases {
        let config = run(env, &[]).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let otlp = &config.otlp;
        assert_eq!(
            [otlp.traces(), otlp.metrics(), otlp.logs()],
            *expected,
            "{name}"
        );
    }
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
        ("HYBRIDGE__RELAY__FILTERED_WORDS", "bad,worse"),
        ("HYBRIDGE__DISCORD__ADMIN_ROLES", "7,8"),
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
    assert_eq!(value("relay.filtered_words"), "bad, worse");
    assert_eq!(value("discord.admin_roles"), "7, 8");
    assert_eq!(value("relay.link_encoder"), "none");
    assert_eq!(value("guild_notifications.enabled"), "true");
}

#[test]
fn settings_from_discord_count_unless_a_variable_sets_them() {
    let stored = [
        ("discord.officer_channel".to_string(), "55".to_string()),
        ("commands.prefix".to_string(), "?".to_string()),
        ("discord.log_channel".to_string(), "not an id".to_string()),
    ];
    let env = [TOKEN, ("HYBRIDGE__COMMANDS__PREFIX", "+")];
    let config = resolve(
        env.iter()
            .map(|(k, v)| (OsString::from(k), OsString::from(v))),
        &stored,
        |_| unreachable!(),
    )
    .unwrap();
    assert_eq!(
        shown(&config, Key::OfficerChannel),
        ("55".into(), Source::Discord)
    );
    assert_eq!(
        shown(&config, Key::Prefix),
        ("+".into(), env_source("HYBRIDGE__COMMANDS__PREFIX"))
    );
    // A stored value that this version cannot read gives way to the default.
    assert_eq!(
        shown(&config, Key::LogChannel),
        ("none".into(), Source::Default)
    );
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
    let errors = resolve(env, &[], |_| unreachable!()).unwrap_err();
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
            "an OTLP protocol other than HTTP with protobuf",
            &[
                TOKEN,
                CHANNEL,
                ENDPOINT,
                ("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc"),
                ("OTEL_EXPORTER_OTLP_TRACES_PROTOCOL", "http/json"),
            ],
            &[],
            &[
                ConfigError::Invalid {
                    source: env_source("OTEL_EXPORTER_OTLP_PROTOCOL"),
                    expected: "http/protobuf",
                },
                ConfigError::Invalid {
                    source: env_source("OTEL_EXPORTER_OTLP_TRACES_PROTOCOL"),
                    expected: "http/protobuf",
                },
            ],
        ),
        (
            "an exporter other than OTLP",
            &[
                TOKEN,
                CHANNEL,
                ENDPOINT,
                ("OTEL_METRICS_EXPORTER", "console"),
            ],
            &[],
            &[ConfigError::Invalid {
                source: env_source("OTEL_METRICS_EXPORTER"),
                expected: "otlp or none",
            }],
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
            "guild channel that is not an ID",
            &[TOKEN, ("HYBRIDGE__DISCORD__GUILD_CHANNEL", "general")],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__DISCORD__GUILD_CHANNEL"),
                expected: "a Discord channel ID",
            }],
        ),
        (
            "officer channel that is not an ID",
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
                ("HYBRIDGE__DISCORD__ADMIN_ROLES", "11,admins"),
            ],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__DISCORD__ADMIN_ROLES"),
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
            "guild channel zero",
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
    let variable = (
        "HYBRIDGE__DISCORD__RANK_ROLES",
        "Officer=11, Guild Master=13",
    );
    let config = run(&[TOKEN, CHANNEL, variable], &[]).unwrap();
    assert_eq!(
        config.setting(Key::RankRoles).0,
        &SettingValue::Ranks(vec![
            ("Officer".into(), NonZeroU64::new(11).unwrap()),
            ("Guild Master".into(), NonZeroU64::new(13).unwrap()),
        ])
    );
    let broken = ("HYBRIDGE__DISCORD__RANK_ROLES", "Officer");
    assert!(run(&[TOKEN, CHANNEL, broken], &[]).is_err());
}
