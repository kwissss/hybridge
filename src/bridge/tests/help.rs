use super::*;

#[test]
fn help_in_the_game_lists_the_game_commands_in_one_line() {
    let (mut core, now) = ready_core_with(knows_steve());
    assert_eq!(
        sends(core.handle(line("Guild > [VIP] Steve [Member]: !help"), now)),
        [Action::SendInGame(
            "gc The commands are !level (!lvl), !skills (!skill, !sa), !catacombs (!cata, !dungeons), !slayer (!slayers), !online, !boop (!bp), !status, !help, !link, !unlink, !inactivity and !back.".into()
        )]
    );
}

#[test]
fn help_on_discord_lists_every_command_by_level_privately() {
    let (mut core, now) = ready_core();
    let actions = core.handle(slash("help", 7, "t1"), now);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    let text = &card_text(card);
    assert!(
        text.starts_with(
            "**For members**\n\
             `/level [player]` (`!lvl`) · Show a player's SkyBlock level\n\
             `/skills [player] [skill]` (`!skill`, `!sa`) · Show a player's skill average, or one skill\n\
             `/catacombs [player] [class]` (`!cata`, `!dungeons`) · Show a player's Catacombs level, or one class level\n\
             `/slayer [player] [slayer]` (`!slayers`) · Show a player's slayer levels, or one slayer\n\
             `/online [rank] [count]` · List the guild members who are online\n\
             `/list` · List every guild member by rank\n\
             `/boop <player>` (`!bp`) · Make the bridge account boop a player\n\
             `/status` · Show if the bridge is connected to Hypixel and Discord\n\
             `/help` · List the commands\n"
        ),
        "{text}"
    );
    let officers = text.find("**For officers**").expect(text);
    let admins = text.find("**For admins**").expect(text);
    assert!(officers < admins, "{text}");
    assert!(
        text[officers..admins].contains(
            "`/invite <player> [rank]` or `!invite <player> [rank]` · Invite a player to the guild"
        ),
        "{text}"
    );
    assert!(
        text[admins..].contains("`/logout` · Log the bridge account out and get a new login link"),
        "{text}"
    ); // Discord allows 4000 characters of text in a card.
    assert!(card.sections.concat().chars().count() <= 4000, "{text}");
}

// Help lists every command with its aliases, one command per line, so a name or an alias on
// two lines would run only one of the two commands.
#[test]
fn no_two_commands_share_a_name_or_an_alias() {
    let (mut core, now) = ready_core();
    let actions = core.handle(slash("help", 7, "t1"), now);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    let mut seen = std::collections::HashMap::new();
    for (line, text) in card_text(card).lines().enumerate() {
        let names: std::collections::HashSet<String> = text
            .split('`')
            .skip(1)
            .step_by(2)
            .filter_map(|written| written.split(' ').next())
            .map(|name| name.trim_start_matches(['/', '!']).to_lowercase())
            .collect();
        for name in names {
            if let Some(first) = seen.insert(name.clone(), line) {
                panic!("{name} is on line {first} and line {line} of help");
            }
        }
    }
    // A change to the layout of help must not leave names unread.
    let mut names: Vec<&str> = seen.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "accept",
            "back",
            "ban",
            "boop",
            "bp",
            "cata",
            "catacombs",
            "demote",
            "dungeons",
            "forcelink",
            "guildinfo",
            "help",
            "history",
            "inactivity",
            "invite",
            "join",
            "kick",
            "leave",
            "level",
            "link",
            "list",
            "log",
            "logout",
            "lvl",
            "member",
            "mute",
            "online",
            "promote",
            "quest",
            "reconnect",
            "sa",
            "setrank",
            "skill",
            "skills",
            "slayer",
            "slayers",
            "slow",
            "status",
            "top",
            "unban",
            "unlink",
            "unmute",
        ]
    );
}
