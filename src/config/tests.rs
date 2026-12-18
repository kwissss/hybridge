use super::*;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io;
use std::num::NonZeroU64;
use std::os::unix::ffi::OsStringExt;

mod errors;
mod otel;
mod settings;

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
        (
            "welcome message off by default",
            &[TOKEN, CHANNEL],
            &[],
            |c| shown(c, Key::Welcome),
            ("false", Source::Default),
        ),
        (
            "welcome template by default",
            &[TOKEN, CHANNEL],
            &[],
            |c| shown(c, Key::WelcomeTemplate),
            ("Welcome to the guild, {player}!", Source::Default),
        ),
        (
            "welcome template from variable",
            &[
                TOKEN,
                CHANNEL,
                ("HYBRIDGE__JOINING__WELCOME_TEMPLATE", "Hi {player}"),
            ],
            &[],
            |c| shown(c, Key::WelcomeTemplate),
            (
                "Hi {player}",
                env_source("HYBRIDGE__JOINING__WELCOME_TEMPLATE"),
            ),
        ),
        (
            "longest inactivity notice by default",
            &[TOKEN, CHANNEL],
            &[],
            |c| shown(c, Key::MaxInactivity),
            ("30d", Source::Default),
        ),
        (
            "longest inactivity notice from variable",
            &[
                TOKEN,
                CHANNEL,
                ("HYBRIDGE__INACTIVITY__MAX_DURATION", "2 weeks"),
            ],
            &[],
            |c| shown(c, Key::MaxInactivity),
            ("14d", env_source("HYBRIDGE__INACTIVITY__MAX_DURATION")),
        ),
        (
            "mute limit turned off by variable",
            &[TOKEN, CHANNEL, ("HYBRIDGE__LIMITS__MUTES", "off")],
            &[],
            |c| shown(c, Key::MuteLimit),
            ("off", env_source("HYBRIDGE__LIMITS__MUTES")),
        ),
        (
            "kick approval turned on by variable",
            &[TOKEN, CHANNEL, ("HYBRIDGE__APPROVAL__KICK", "true")],
            &[],
            |c| shown(c, Key::KickApproval),
            ("true", env_source("HYBRIDGE__APPROVAL__KICK")),
        ),
        (
            "last seen condition off by default",
            &[TOKEN, CHANNEL],
            &[],
            |c| shown(c, Key::PurgeLastSeen),
            ("off", Source::Default),
        ),
        (
            "guild experience condition from variable",
            &[TOKEN, CHANNEL, ("HYBRIDGE__PURGE__MIN_EXPERIENCE", "75000")],
            &[],
            |c| shown(c, Key::PurgeExperience),
            ("75000", env_source("HYBRIDGE__PURGE__MIN_EXPERIENCE")),
        ),
        (
            "new member days from variable",
            &[TOKEN, CHANNEL, ("HYBRIDGE__PURGE__NEW_MEMBER_DAYS", "14")],
            &[],
            |c| shown(c, Key::PurgeNewMembers),
            ("14", env_source("HYBRIDGE__PURGE__NEW_MEMBER_DAYS")),
        ),
        (
            "protected ranks from variable",
            &[
                TOKEN,
                CHANNEL,
                ("HYBRIDGE__PURGE__PROTECTED_RANKS", "Guild Master,Veteran"),
            ],
            &[],
            |c| shown(c, Key::ProtectedRanks),
            (
                "Guild Master, Veteran",
                env_source("HYBRIDGE__PURGE__PROTECTED_RANKS"),
            ),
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
    assert_eq!(row("inactivity.max_duration"), Some(("30d", "default")));
    assert_eq!(row("limits.kicks"), Some(("10", "default")));
    assert_eq!(row("approval.kick"), Some(("false", "default")));
    assert_eq!(
        row("guild_notifications.logins"),
        Some(("latest", "default"))
    );
    assert_eq!(rows.len(), 44);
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
