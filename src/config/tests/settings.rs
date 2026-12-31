use super::*;

fn with_stored(env: &[(&str, &str)], stored: &[(&str, &str)]) -> Config {
    let stored: Vec<(String, String)> = stored
        .iter()
        .map(|(key, text)| (key.to_string(), text.to_string()))
        .collect();
    resolve(
        env.iter()
            .map(|(k, v)| (OsString::from(k), OsString::from(v))),
        &stored,
        |_| unreachable!(),
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"))
}

#[test]
fn every_setting_reads_back_its_own_stored_text() {
    let rows = [
        ("discord.guild_channel", "42"),
        ("discord.officer_channel", "43"),
        ("discord.log_channel", "45"),
        ("discord.officer_roles", "21,22"),
        ("discord.admin_roles", "23"),
        ("discord.verified_role", "31"),
        ("discord.link_channel", "46"),
        ("discord.guild_member_roles", "32,36"),
        ("discord.join_roles", "35,37"),
        ("discord.rank_roles", "Officer=11,Guild Master=13"),
        ("discord.sync_nicknames", "true"),
        ("discord.nickname_exempt_roles", "38,39"),
        ("discord.auto_link", "true"),
        ("commands.prefix", "?"),
        ("commands.in_game", "false"),
        ("commands.fun", "false"),
        ("commands.8ball_answers", "ask Bob, he knows|yes!"),
        ("commands.auction_prices", "false"),
        ("commands.networth", "false"),
        ("coleweight.enabled", "false"),
        ("coleweight.leaderboards", "true"),
        ("relay.link_encoder", "none"),
        ("relay.reactions", "false"),
        ("relay.filtered_words", "bad,very bad"),
        ("guild_notifications.logins", "off"),
        ("joining.auto_accept", "true"),
        ("joining.min_level", "100"),
        ("joining.max_coleweight_place", "17745"),
        ("joining.waitlist_channel", "47"),
        ("joining.welcome", "true"),
        ("joining.welcome_template", "Hi {player}"),
        ("inactivity.max_duration", "14d"),
        ("limits.kicks", "3"),
        ("limits.mutes", "off"),
        ("limits.bans", "7"),
        ("approval.kick", "true"),
        ("approval.ban", "true"),
        ("approval.demote", "true"),
        ("purge.last_seen_days", "30"),
        ("purge.min_experience", "75000"),
        ("purge.new_member_days", "14"),
        ("purge.protected_ranks", "Guild Master,Veteran"),
        ("auto_ranks.enabled", "true"),
        ("auto_ranks.demote_lost_place", "true"),
        ("relay.chat_look", "player"),
        ("relay.card_head", "large"),
        ("relay.player_post", "card"),
        ("relay.chat_time", "true"),
        ("relay.hypixel_rank", "true"),
        ("relay.guild_rank", "false"),
        ("relay.chat_color", "plus"),
        ("hypixel_news.status", "false"),
        ("hypixel_news.skyblock_updates", "false"),
        ("hypixel_news.new_mayor", "true"),
        ("hypixel_news.election_opens", "true"),
        ("hypixel_news.fishing_festival", "true"),
        ("hypixel_news.spooky_festival", "true"),
        ("hypixel_news.season_of_jerry", "true"),
    ];
    let mut names: Vec<&str> = rows.iter().map(|(name, _)| *name).collect();
    let mut keys: Vec<&str> = KEYS.iter().map(|key| key.name()).collect();
    names.sort_unstable();
    keys.sort_unstable();
    assert_eq!(names, keys);
    let config = with_stored(&[TOKEN], &rows);
    for (name, text) in rows {
        let key = Key::from_name(name).unwrap();
        let (value, source) = config.setting(key);
        assert_eq!(source, &Source::Discord, "{name}");
        assert_eq!(key.stored(value).as_deref(), Some(text), "{name}");
    }
}

#[test]
fn each_kind_of_setting_comes_from_a_variable_the_store_or_its_default() {
    // The setting, its text in a variable and in the store, and the values that the start
    // log shows from each, then the default.
    let cases = [
        ("discord.log_channel", "77", "78", "77", "78", "none"),
        ("discord.verified_role", "31", "32", "31", "32", "none"),
        ("discord.admin_roles", "7, 8", "9", "7, 8", "9", "none"),
        (
            "discord.guild_member_roles",
            "32, 35",
            "33",
            "32, 35",
            "33",
            "none",
        ),
        ("discord.join_roles", "36, 37", "38", "36, 37", "38", "none"),
        (
            "discord.nickname_exempt_roles",
            "39, 40",
            "41",
            "39, 40",
            "41",
            "none",
        ),
        (
            "discord.rank_roles",
            "Officer=11, Member=12",
            "Officer=13",
            "Officer=11,Member=12",
            "Officer=13",
            "none",
        ),
        ("approval.ban", "true", "true", "true", "true", "false"),
        (
            "guild_notifications.logins",
            "on",
            "off",
            "on",
            "off",
            "grouped",
        ),
        ("commands.prefix", "+", "?", "+", "?", "!"),
        (
            "commands.in_game",
            "false",
            "false",
            "false",
            "false",
            "true",
        ),
        ("commands.fun", "false", "false", "false", "false", "true"),
        (
            "coleweight.enabled",
            "false",
            "false",
            "false",
            "false",
            "true",
        ),
        (
            "relay.link_encoder",
            "none",
            "none",
            "none",
            "none",
            "pridge",
        ),
        (
            "relay.chat_look",
            "player",
            "player",
            "player",
            "player",
            "card",
        ),
        ("relay.card_head", "large", "off", "large", "off", "small"),
        ("relay.player_post", "card", "card", "card", "card", "text"),
        ("relay.chat_time", "true", "true", "true", "true", "false"),
        (
            "relay.reactions",
            "false",
            "false",
            "false",
            "false",
            "true",
        ),
        (
            "relay.hypixel_rank",
            "true",
            "true",
            "true",
            "true",
            "false",
        ),
        (
            "relay.guild_rank",
            "false",
            "false",
            "false",
            "false",
            "true",
        ),
        (
            "relay.chat_color",
            "guild_rank",
            "none",
            "guild_rank",
            "none",
            "rank",
        ),
        (
            "relay.filtered_words",
            "bad, worse",
            "ugly",
            "bad, worse",
            "ugly",
            "none",
        ),
        (
            "purge.protected_ranks",
            "Guild Master",
            "Veteran,Elite",
            "Guild Master",
            "Veteran, Elite",
            "none",
        ),
        ("joining.min_level", "100", "200", "100", "200", "0"),
        (
            "joining.max_coleweight_place",
            "17745",
            "off",
            "17745",
            "off",
            "off",
        ),
        (
            "joining.welcome_template",
            "Hi {player}",
            "Hello {player}",
            "Hi {player}",
            "Hello {player}",
            "Welcome to the guild, {player}!",
        ),
        (
            "inactivity.max_duration",
            "2 weeks",
            "7d",
            "14d",
            "7d",
            "30d",
        ),
        ("limits.bans", "off", "2", "off", "2", "5"),
        ("purge.new_member_days", "14", "off", "14", "off", "off"),
        (
            "purge.min_experience",
            "75000",
            "1000",
            "75000",
            "1000",
            "off",
        ),
    ];
    for (name, variable, stored, from_variable, from_store, default) in cases {
        let key = Key::from_name(name).unwrap();
        let (section, field) = name.split_once('.').unwrap();
        let var = format!(
            "HYBRIDGE__{}__{}",
            section.to_uppercase(),
            field.to_uppercase()
        );
        let shown = |config: &Config| {
            let (value, source) = config.setting(key);
            (value.show(), source.clone())
        };
        let config = with_stored(&[TOKEN, (&var, variable)], &[(name, stored)]);
        assert_eq!(
            shown(&config),
            (from_variable.into(), env_source(&var)),
            "{name}"
        );
        let config = with_stored(&[TOKEN], &[(name, stored)]);
        assert_eq!(
            shown(&config),
            (from_store.into(), Source::Discord),
            "{name}"
        );
        let config = with_stored(&[TOKEN], &[]);
        assert_eq!(shown(&config), (default.into(), Source::Default), "{name}");
    }
}

#[test]
fn off_in_any_case_turns_a_limit_or_a_condition_off() {
    for (name, var) in [
        ("limits.mutes", "HYBRIDGE__LIMITS__MUTES"),
        ("purge.last_seen_days", "HYBRIDGE__PURGE__LAST_SEEN_DAYS"),
    ] {
        let key = Key::from_name(name).unwrap();
        let config = with_stored(&[TOKEN, (var, "OFF")], &[]);
        let (value, source) = config.setting(key);
        assert_eq!(
            (value.show(), source),
            ("off".into(), &env_source(var)),
            "{name}"
        );
        let config = with_stored(&[TOKEN], &[(name, " Off ")]);
        assert_eq!(config.setting(key).0.show(), "off", "{name}");
        assert_eq!(config.setting(key).1, &Source::Discord, "{name}");
    }
}

#[test]
fn each_choice_of_a_pick_one_setting_reads_from_its_word() {
    let rows = [
        ("relay.chat_look", "card"),
        ("relay.chat_look", "player"),
        ("relay.card_head", "off"),
        ("relay.card_head", "small"),
        ("relay.card_head", "large"),
        ("relay.player_post", "text"),
        ("relay.player_post", "card"),
        ("relay.chat_color", "rank"),
        ("relay.chat_color", "plus"),
        ("relay.chat_color", "guild_rank"),
        ("relay.chat_color", "none"),
        ("relay.link_encoder", "pridge"),
        ("relay.link_encoder", "none"),
        ("guild_notifications.logins", "on"),
        ("guild_notifications.logins", "grouped"),
        ("guild_notifications.logins", "off"),
    ];
    for (name, word) in rows {
        let key = Key::from_name(name).unwrap();
        let var = format!("HYBRIDGE__{}", name.replace('.', "__").to_uppercase());
        let config = with_stored(&[TOKEN, (&var, word)], &[]);
        let (value, source) = config.setting(key);
        assert_eq!(
            (value.show(), source),
            (word.into(), &env_source(&var)),
            "{name}"
        );
    }
}

#[test]
fn latest_as_the_login_notices_reads_as_grouped_without_a_warning() {
    let var = "HYBRIDGE__GUILD_NOTIFICATIONS__LOGINS";
    let cases = [
        (with_stored(&[TOKEN, (var, "latest")], &[]), env_source(var)),
        (
            with_stored(&[TOKEN], &[("guild_notifications.logins", "latest")]),
            Source::Discord,
        ),
    ];
    for (config, source) in cases {
        let (value, from) = config.setting(Key::LoginNotices);
        assert_eq!((value.show(), from), ("grouped".into(), &source));
        assert_eq!(config.unreadable, [], "{source}");
    }
}

#[test]
fn a_stored_value_that_does_not_parse_gives_the_default_and_is_named_once() {
    type Case<'a> = (
        &'a str,
        &'a [(&'a str, &'a str)],
        &'a [(&'a str, &'a str)],
        // The key, the value for the log, and the default.
        &'a [(&'a str, &'a str, &'a str)],
    );
    let cases: &[Case] = &[
        (
            "a setting of the panel",
            &[TOKEN],
            &[("discord.log_channel", "not an id"), ("limits.kicks", "3")],
            &[("discord.log_channel", "not an id", "none")],
        ),
        (
            "two settings",
            &[TOKEN],
            &[("discord.log_channel", "x"), ("limits.kicks", "many")],
            &[
                ("discord.log_channel", "x", "none"),
                ("limits.kicks", "many", "10"),
            ],
        ),
        (
            "a setting outside the panel",
            &[TOKEN],
            &[("metrics.port", "none")],
            &[("metrics.port", "none", "9090")],
        ),
        (
            "a secret",
            &[TOKEN],
            &[("hypixel.api_key", "")],
            &[("hypixel.api_key", "[hidden]", "none")],
        ),
        (
            "a variable wins",
            &[TOKEN, ("HYBRIDGE__DISCORD__LOG_CHANNEL", "45")],
            &[("discord.log_channel", "not an id")],
            &[],
        ),
    ];
    for (name, env, stored, expected) in cases {
        let config = with_stored(env, stored);
        let unreadable: Vec<(&str, &str)> = config
            .unreadable
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let named: Vec<(&str, &str)> = expected.iter().map(|row| (row.0, row.1)).collect();
        assert_eq!(unreadable, named, "{name}");
        let rows = config.rows();
        for (key, _, default) in *expected {
            let row = (key.to_string(), default.to_string(), "default".to_string());
            assert!(rows.contains(&row), "{name}: {rows:?}");
        }
    }
}

#[test]
fn the_backup_count_is_seven_by_default_and_comes_from_its_variable() {
    let shown = |env: &[(&str, &str)]| {
        let rows = run(env, &[]).unwrap().rows();
        rows.into_iter().find(|row| row.0 == "backups.keep")
    };
    let row =
        |value: &str, source: &str| Some(("backups.keep".into(), value.into(), source.into()));
    assert_eq!(shown(&[TOKEN]), row("7", "default"));
    let variable = "HYBRIDGE__BACKUPS__KEEP";
    assert_eq!(shown(&[TOKEN, (variable, "30")]), row("30", variable));
    assert_eq!(shown(&[TOKEN, (variable, "0")]), row("0", variable));
    assert_eq!(
        run(&[TOKEN, (variable, "-1")], &[]).unwrap_err(),
        [ConfigError::Invalid {
            source: env_source(variable),
            expected: "a whole number, 0 or more",
        }]
    );
}

#[test]
fn the_player_history_keeps_seven_days_by_default_and_takes_days_or_forever() {
    let variable = "HYBRIDGE__PLAYER_HISTORY__KEEP";
    let shown = |env: &[(&str, &str)]| {
        let rows = run(env, &[]).unwrap().rows();
        rows.into_iter().find(|row| row.0 == "player_history.keep")
    };
    let row = |value: &str, source: &str| {
        Some(("player_history.keep".into(), value.into(), source.into()))
    };
    assert_eq!(shown(&[TOKEN]), row("7d", "default"));
    for value in ["7d", "365d", "forever"] {
        assert_eq!(shown(&[TOKEN, (variable, value)]), row(value, variable));
    }
    for value in [
        "", "6d", "0d", "7", "d", "7 d", "7h", "+7d", "-7d", "7.5d", "Forever",
    ] {
        assert_eq!(
            run(&[TOKEN, (variable, value)], &[]).unwrap_err(),
            [ConfigError::Invalid {
                source: env_source(variable),
                expected: "a number of days, 7 or more, such as 30d, or forever",
            }],
            "{value:?}"
        );
    }
}

#[test]
fn raw_commands_are_off_by_default_and_come_from_their_variable() {
    let shown = |env: &[(&str, &str)]| {
        let rows = run(env, &[]).unwrap().rows();
        rows.into_iter().find(|row| row.0 == "debug.raw_commands")
    };
    let row = |value: &str, source: &str| {
        Some(("debug.raw_commands".into(), value.into(), source.into()))
    };
    assert_eq!(shown(&[TOKEN]), row("false", "default"));
    let variable = "HYBRIDGE__DEBUG__RAW_COMMANDS";
    assert_eq!(shown(&[TOKEN, (variable, "true")]), row("true", variable));
    assert_eq!(
        run(&[TOKEN, (variable, "maybe")], &[]).unwrap_err(),
        [ConfigError::Invalid {
            source: env_source(variable),
            expected: "true or false",
        }]
    );
}

#[test]
fn the_test_webhook_is_none_by_default_and_comes_from_its_variable() {
    let shown = |env: &[(&str, &str)]| {
        let rows = run(env, &[]).unwrap().rows();
        rows.into_iter().find(|row| row.0 == "debug.test_webhook")
    };
    let row = |value: &str, source: &str| {
        Some(("debug.test_webhook".into(), value.into(), source.into()))
    };
    assert_eq!(shown(&[TOKEN]), row("none", "default"));
    let variable = "HYBRIDGE__DEBUG__TEST_WEBHOOK";
    assert_eq!(shown(&[TOKEN, (variable, "70")]), row("70", variable));
}

#[test]
fn the_address_of_the_lowest_bins_comes_from_its_variable() {
    let shown = |env: &[(&str, &str)]| {
        let config = run(env, &[]).unwrap();
        (
            config.lowest_bins.value.to_string(),
            config.lowest_bins.source,
        )
    };
    assert_eq!(
        shown(&[TOKEN]),
        (
            "https://lb.tricked.dev/lowestbins?type=auction&price=available".into(),
            Source::Default
        )
    );
    let variable = "HYBRIDGE__LOWEST_BINS__URL";
    let own = "http://lowestbins:8080/lowestbins?price=available";
    assert_eq!(
        shown(&[TOKEN, (variable, own)]),
        (own.into(), env_source(variable))
    );
    for wrong in ["lowestbins:8080", "ftp://example.com/bins", "bins"] {
        assert_eq!(
            run(&[TOKEN, (variable, wrong)], &[]).unwrap_err(),
            [ConfigError::Invalid {
                source: env_source(variable),
                expected: "an http or https URL",
            }],
            "{wrong}"
        );
    }
}

// A database or a deployment can still hold the embed look.
#[test]
fn the_values_of_the_removed_embed_look_do_not_stop_the_start() {
    let look = "HYBRIDGE__RELAY__CHAT_LOOK";
    let config = with_stored(&[TOKEN], &[("relay.chat_look", "embed")]);
    assert_eq!(
        shown(&config, Key::ChatLook),
        ("card".into(), Source::Discord)
    );
    assert_eq!(config.unreadable, []);
    let config = with_stored(&[TOKEN, (look, "embed")], &[]);
    assert_eq!(
        shown(&config, Key::ChatLook),
        ("card".into(), env_source(look))
    );
}

#[test]
fn the_variable_of_a_removed_setting_stops_the_start_and_is_named() {
    let removed = "HYBRIDGE__GUILD_NOTIFICATIONS__CHANNEL";
    for var in [removed.to_owned(), format!("{removed}_FILE")] {
        assert_eq!(
            run(&[TOKEN, (&var, "77")], &[("77", "77")]).unwrap_err(),
            [ConfigError::Unknown {
                source: env_source(&var)
            }]
        );
    }
}

#[test]
fn admin_users_are_none_by_default_and_come_from_their_variable() {
    let shown = |env: &[(&str, &str)]| {
        let rows = run(env, &[]).unwrap().rows();
        rows.into_iter().find(|row| row.0 == "discord.admin_users")
    };
    let row = |value: &str, source: &str| {
        Some(("discord.admin_users".into(), value.into(), source.into()))
    };
    assert_eq!(shown(&[TOKEN]), row("none", "default"));
    let variable = "HYBRIDGE__DISCORD__ADMIN_USERS";
    assert_eq!(shown(&[TOKEN, (variable, "7, 8")]), row("7, 8", variable));
    assert_eq!(
        run(&[TOKEN, (variable, "7,alice")], &[]).unwrap_err(),
        [ConfigError::Invalid {
            source: env_source(variable),
            expected: "a list of Discord user IDs",
        }]
    );
}
