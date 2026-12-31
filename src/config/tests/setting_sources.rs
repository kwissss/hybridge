use super::settings::with_stored;
use super::*;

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
