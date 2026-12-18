use super::*;

#[test]
fn help_in_the_game_lists_the_game_commands_in_one_line() {
    let (mut core, now) = ready_core();
    assert_eq!(
        sends(core.handle(line("Guild > [VIP] Steve [Member]: !help"), now)),
        [Action::SendInGame(
            "gc The commands are !level, !skills, !catacombs, !slayer, !online, !boop, !status, !help, !link, !unlink, !inactivity and !back.".into()
        )]
    );
}

#[test]
fn help_on_discord_lists_every_command_by_level_privately() {
    let (mut core, now) = ready_core();
    let actions = core.handle(slash("help", 7, "t1"), now);
    let [
        Action::Respond {
            response:
                Response::Embed {
                    embed,
                    ephemeral: true,
                },
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    let text = &embed.description;
    assert!(
        text.starts_with(
            "**For members**\n\
             `/level <player>` · Show a player's SkyBlock level\n\
             `/skills <player> [skill]` · Show a player's skill average, or one skill\n\
             `/catacombs <player> [class]` · Show a player's Catacombs level, or one class level\n\
             `/slayer <player> [slayer]` · Show a player's slayer levels, or one slayer\n\
             `/online [rank] [count]` · List the guild members who are online\n\
             `/list` · List every guild member by rank\n\
             `/boop <player>` · Make the bridge account boop a player\n\
             `/status` · Show whether the bridge is connected to Hypixel and Discord\n\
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
        text[admins..]
            .contains("`/logout` · Log the bridge account out and start a new Microsoft login"),
        "{text}"
    );
}
