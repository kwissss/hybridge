use super::*;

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
                reason: "entity not found".into(),
            },
            "HYBRIDGE__DISCORD__TOKEN_FILE: cannot read the file that it names: entity not found",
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
        let error: Box<dyn std::error::Error + Send + Sync> = Box::new(error);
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
                expected: "a string that is not empty and has no line break or other control character",
            }],
        ),
        (
            "a Discord server that is no ID",
            &[TOKEN, CHANNEL, ("HYBRIDGE__DISCORD__SERVER", "my server")],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__DISCORD__SERVER"),
                expected: "a Discord ID",
            }],
        ),
        (
            "a prefix of more than one sign",
            &[TOKEN, CHANNEL, ("HYBRIDGE__COMMANDS__PREFIX", "hb.")],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__COMMANDS__PREFIX"),
                expected: "one of these signs: ! ? . - + $ % & = * _ ~ >",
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
            // A pick-one setting reads its exact word, as a flag does.
            "chat look in capitals",
            &[TOKEN, CHANNEL, ("HYBRIDGE__RELAY__CHAT_LOOK", "Card")],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__RELAY__CHAT_LOOK"),
                expected: "card or player",
            }],
        ),
        (
            "unknown chat color",
            &[TOKEN, CHANNEL, ("HYBRIDGE__RELAY__CHAT_COLOR", "red")],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__RELAY__CHAT_COLOR"),
                expected: "rank, plus, guild_rank, or none",
            }],
        ),
        (
            "unknown login notices",
            &[
                TOKEN,
                CHANNEL,
                ("HYBRIDGE__GUILD_NOTIFICATIONS__LOGINS", "all"),
            ],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__GUILD_NOTIFICATIONS__LOGINS"),
                expected: "on, grouped, or off",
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
                expected: "one of these signs: ! ? . - + $ % & = * _ ~ >",
            }],
        ),
        (
            // The form refuses the same prefix.
            "command prefix with a space",
            &[TOKEN, CHANNEL, ("HYBRIDGE__COMMANDS__PREFIX", "a b")],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__COMMANDS__PREFIX"),
                expected: "one of these signs: ! ? . - + $ % & = * _ ~ >",
            }],
        ),
        (
            "empty welcome template",
            &[TOKEN, CHANNEL, ("HYBRIDGE__JOINING__WELCOME_TEMPLATE", " ")],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__JOINING__WELCOME_TEMPLATE"),
                expected: "a welcome message that fits one line of guild chat",
            }],
        ),
        (
            "daily limit that is no number",
            &[TOKEN, CHANNEL, ("HYBRIDGE__LIMITS__BANS", "few")],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__LIMITS__BANS"),
                expected: "a number a day, such as 10, or off",
            }],
        ),
        (
            // A zero would put every member who is not online on the purge list.
            "last seen condition of zero days",
            &[TOKEN, CHANNEL, ("HYBRIDGE__PURGE__LAST_SEEN_DAYS", "0")],
            &[],
            &[ConfigError::Invalid {
                source: env_source("HYBRIDGE__PURGE__LAST_SEEN_DAYS"),
                expected: "a whole number above 0, such as 30, or off",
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

// The errors go to the log.
#[test]
fn a_secret_in_place_of_its_file_stays_out_of_the_error() {
    for var in [
        "HYBRIDGE__DISCORD__TOKEN",
        "HYBRIDGE__HYPIXEL__API_KEY",
        "HYBRIDGE__HYPIXEL__GUILD_KEY",
    ] {
        let file_var = format!("{var}_FILE");
        let mut env = vec![CHANNEL, (&file_var, "s3cret")];
        if var != TOKEN.0 {
            env.push(TOKEN);
        }
        let errors = run(&env, &[]).unwrap_err();
        let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
        let expected = format!("{file_var}: cannot read the file that it names: entity not found");
        assert_eq!(shown, [expected]);
        assert!(!format!("{errors:?}").contains("s3cret"), "{errors:?}");
    }
}

const PREFIXES: [(Key, &str); 1] = [(Key::Prefix, "HYBRIDGE__COMMANDS__PREFIX")];

#[test]
fn a_prefix_in_a_variable_is_one_of_the_signs() {
    for (key, var) in PREFIXES {
        for sign in [
            "!", "?", ".", "-", "+", "$", "%", "&", "=", "*", "_", "~", ">",
        ] {
            let config = run(&[TOKEN, CHANNEL, (var, sign)], &[]).unwrap();
            assert_eq!(shown(&config, key), (sign.into(), env_source(var)));
        }
        for text in ["hb!", "!!", "a", "/", "@", "#", ",", "|", "`", "§", " ", ""] {
            let errors = run(&[TOKEN, CHANNEL, (var, text)], &[]).unwrap_err();
            let expected = "one of these signs: ! ? . - + $ % & = * _ ~ >";
            let source = env_source(var);
            assert_eq!(
                errors,
                [ConfigError::Invalid { source, expected }],
                "{var} {text:?}"
            );
        }
    }
}

#[test]
fn a_stored_prefix_of_more_than_one_sign_gives_way_to_the_default() {
    for ((key, _), default) in PREFIXES.into_iter().zip(["!"]) {
        let stored = [(key.name().to_string(), "hb!".to_string())];
        let vars = [TOKEN].map(|(name, value)| (OsString::from(name), OsString::from(value)));
        let config = resolve(vars, &stored, |_| unreachable!()).unwrap();
        assert_eq!(shown(&config, key), (default.into(), Source::Default));
        assert_eq!(config.unreadable, stored);
    }
}
