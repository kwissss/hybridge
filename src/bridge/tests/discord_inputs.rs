use super::*;

pub(super) fn interaction(token: &str) -> Interaction {
    Interaction {
        id: NonZeroU64::new(500).unwrap(),
        token: token.into(),
    }
}

pub(super) fn slash(name: &str, user: u64, token: &str) -> Event {
    slash_with_roles(name, user, token, &[])
}

pub(super) fn slash_with_roles(name: &str, user: u64, token: &str, roles: &[u64]) -> Event {
    Event::SlashCommand(SlashCommand {
        interaction: interaction(token),
        name: name.into(),
        arguments: Vec::new(),
        channel: OTHER_CHANNEL,
        user: NonZeroU64::new(user).unwrap(),
        author: self::user("Alice"),
        roles: roles
            .iter()
            .map(|&role| NonZeroU64::new(role).unwrap())
            .collect(),
        manager: false,
        server: Some(SERVER),
    })
}

pub(super) fn user(display_name: &str) -> DiscordUser {
    DiscordUser {
        display_name: display_name.into(),
        username: "alice".into(),
        bot: false,
    }
}

pub(super) fn message(content: &str) -> DiscordMessage {
    DiscordMessage {
        id: MESSAGE_ID,
        channel: GUILD_CHANNEL,
        user: NonZeroU64::new(9).unwrap(),
        author: user("Alice"),
        roles: Vec::new(),
        content: content.into(),
        forwarded: false,
        reply_to: None,
        sticker_names: Vec::new(),
        attachments: Vec::new(),
        voice_message: None,
        poll: None,
        names: MentionNames::default(),
        server: NonZeroU64::new(77),
        resent: false,
    }
}

pub(super) fn discord(author: &str, content: &str) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        author: user(author),
        ..message(content)
    }))
}

pub(super) fn discord_with_id(id: u64, content: &str) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        id: NonZeroU64::new(id).unwrap(),
        ..message(content)
    }))
}

pub(super) fn slash_in(channel: NonZeroU64, name: &str, argument: Option<&str>) -> Event {
    Event::SlashCommand(SlashCommand {
        interaction: interaction("t1"),
        name: name.into(),
        arguments: argument.into_iter().map(String::from).collect(),
        channel,
        user: NonZeroU64::new(7).unwrap(),
        author: user("Alice"),
        roles: vec![NonZeroU64::new(ADMIN_ROLE).unwrap()],
        manager: false,
        server: Some(SERVER),
    })
}

// A member without roles presses a control on the bridge's server.
pub(super) fn control_press(interaction: Interaction, control: impl Into<String>) -> Press {
    Press {
        interaction,
        kind: PressKind::Control,
        control: control.into(),
        message: None,
        values: Vec::new(),
        bots: Vec::new(),
        user: NonZeroU64::new(7).unwrap(),
        username: "alice".into(),
        name: "Alice".into(),
        avatar: String::new(),
        roles: Vec::new(),
        manager: false,
        server: Some(SERVER),
    }
}
