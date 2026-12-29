use super::*;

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
    assert_eq!(row("discord.server"), Some(("none", "default")));
    assert_eq!(row("metrics.port"), Some(("9090", "default")));
    assert_eq!(row("commands.prefix"), Some(("!", "default")));
    assert_eq!(row("discord.officer_channel"), Some(("none", "default")));
    assert_eq!(row("relay.link_encoder"), Some(("pridge", "default")));
    assert_eq!(row("relay.filtered_words"), Some(("none", "default")));
    assert_eq!(row("hypixel.api_key"), Some(("none", "default")));
    assert_eq!(row("discord.rank_roles"), Some(("none", "default")));
    assert_eq!(row("commands.fun"), Some(("true", "default")));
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
    assert_eq!(row("otel.metrics_exporter"), Some(("otlp", "default")));
    assert_eq!(row("otel.traces_exporter"), Some(("otlp", "default")));
    assert_eq!(row("inactivity.max_duration"), Some(("30d", "default")));
    assert_eq!(row("limits.kicks"), Some(("10", "default")));
    assert_eq!(row("approval.kick"), Some(("false", "default")));
    assert_eq!(
        row("guild_notifications.logins"),
        Some(("grouped", "default"))
    );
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
fn the_guild_key_is_optional_and_the_start_log_hides_both_keys() {
    let row = |rows: Vec<(String, String, String)>| {
        rows.into_iter().find(|row| row.0 == "hypixel.guild_key")
    };
    let none = run(&[TOKEN, CHANNEL], &[]).unwrap().rows();
    let expected = ["hypixel.guild_key", "none", "default"].map(String::from);
    assert_eq!(row(none), Some(expected.into()));
    let keys = [
        ("HYBRIDGE__HYPIXEL__API_KEY", "k3y-value"),
        ("HYBRIDGE__HYPIXEL__GUILD_KEY", "gu1ld-value"),
    ];
    let config = run(&[TOKEN, CHANNEL, keys[0], keys[1]], &[]).unwrap();
    let shown = format!("{:?} {config:?}", config.rows());
    assert!(
        !shown.contains("k3y-value") && !shown.contains("gu1ld-value"),
        "{shown}"
    );
    let expected = ["hypixel.guild_key", "[hidden]", keys[1].0].map(String::from);
    assert_eq!(row(config.rows()), Some(expected.into()));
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
    assert_eq!(value("commands.fun"), "true");
}

#[test]
fn secrets_are_hidden() {
    let config = run(&[TOKEN, CHANNEL], &[]).unwrap();
    let shown = format!("{config:?}");
    assert!(!shown.contains("t0ken"), "{shown}");
    assert!(shown.contains("[hidden]"), "{shown}");
}
