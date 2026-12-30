use super::help_words::{FUN_OFF, answer_in_game};
use super::*;

// The private card of /help with a word, or without one when the word is empty.
pub(super) fn card_for(settings: Settings, word: &str) -> Card {
    let (mut core, now) = ready_core_with(settings);
    let actions = core.handle(slash_in(OTHER_CHANNEL, "help", Some(word)), now);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{word}: {actions:?}");
    };
    card.clone()
}

#[test]
fn help_on_discord_shows_the_section_of_a_category() {
    let fun = answer(
        "Fun",
        "`/8ball <question>` (`!8b`) · Ask the magic 8ball a question\n\
         `/coinflip` (`!cf`, `!coin`) · Flip a coin\n\
         `/dice [kind]` (`!roll`) · Roll SkyBlock's Archfiend Dice\n\
         `/pick <options>` (`!choose`) · Let the bridge pick one of your options\n\
         `/dicestats [player]` · Show the dice stats of a player\n\
         `/dicetop` · Show who won the most with the dice",
        GREEN,
    );
    for word in ["fun", "FUN", "fun...", "/fun", " fun x7f"] {
        assert_eq!(card_for(settings(), word), fun, "{word}");
    }
    let skyblock = card_text(&card_for(settings(), "skyblock"));
    assert!(
        skyblock
            .starts_with("`!level [player] [profile]` (`!lvl`, `!sblvl`, `!sblevel`, `!skyblocklevel`) · Show a player's SkyBlock level\n"),
        "{skyblock}"
    );
    assert!(
        skyblock.ends_with("\n-# Commands with `!` work in the bridge channels."),
        "{skyblock}"
    );
    assert_eq!(skyblock.lines().count(), 35, "{skyblock}");
    // These two work only on Discord, so the game does not list them.
    let guild = card_text(&card_for(settings().with_soopy_commands(true), "guild"));
    for row in ["`/list` · ", "`/member <player>` · "] {
        assert!(guild.contains(row), "{row}: {guild}");
    }
    assert_eq!(guild.lines().count(), 16, "{guild}");
}

#[test]
fn help_on_discord_explains_one_command() {
    let catacombs = answer(
        "Catacombs",
        "`!catacombs [player] [class] [profile]` · For members, in the bridge channels\n\
         Show a player's Catacombs level, or one class level\n\
         `player` · Minecraft name\n\
         `class` · One class, such as mage\n\
         `profile` · A profile, such as Apple\n\
         Short names: `!cata`, `!dungeons`, `!dungeon`, `!catacomb`, `!ca`, `!classaverage`, `!secrets`",
        GREEN,
    );
    let floor = answer(
        "Dungeon Floor",
        "`!f1 to !f7, !m1 to !m7 [player] [profile]` · For members, in the bridge channels\n\
         Show a player's runs of a dungeon floor\n\
         `player` · Minecraft name\n\
         `profile` · A profile, such as Apple",
        GREEN,
    );
    for (word, expected) in [
        ("catacombs", catacombs.clone()),
        ("!cata", catacombs),
        ("floor", floor.clone()),
        ("f7", floor),
        (
            "level",
            answer(
                "SkyBlock Level",
                "`!level [player] [profile]` · For members, in the bridge channels\n\
                 Show a player's SkyBlock level\n\
                 `player` · Minecraft name\n\
                 `profile` · A profile, such as Apple\n\
                 Short names: `!lvl`, `!sblvl`, `!sblevel`, `!skyblocklevel`",
                GREEN,
            ),
        ),
        (
            "dice stats",
            answer(
                "Dice stats",
                "`/dicestats [player]` · For members\n\
                 Show the dice stats of a player\n\
                 `player` · Minecraft name",
                GREEN,
            ),
        ),
        (
            "invite",
            answer(
                "Invite",
                "`/invite <player> [rank]` or `!invite <player> [rank]` · For officers\n\
                 Invite a player to the guild\n\
                 `player` · Minecraft name\n\
                 `rank` · Their rank once they join",
                GREEN,
            ),
        ),
        (
            "/logout",
            answer(
                "Log out",
                "`/logout` · For admins\n\
                 Log the bridge account out and get a new login link",
                GREEN,
            ),
        ),
        (
            "config",
            answer(
                "Config",
                "`/config [area]` · For officers and admins\n\
                 Open the settings panel",
                GREEN,
            ),
        ),
        (
            "xyz",
            answer(
                "Help",
                "No command or category is named that. Try /help.",
                RED,
            ),
        ),
    ] {
        assert_eq!(card_for(settings(), word), expected, "{word}");
    }
}

#[test]
fn help_on_discord_shows_the_soopy_commands_for_one_of_them() {
    let on = settings().with_soopy_commands(true);
    for word in ["soopy", "lbpos", "-skilllevel"] {
        let card = card_for(on.clone(), word);
        let text = card.sections.concat();
        assert!(
            text.starts_with(
                "**From Soopy**\nType `-` before one, such as `-nw`. `/help` cannot explain them.\nnw (networth), skills, "
            ),
            "{word}: {text}"
        );
        // A card of its own has room for every short name.
        assert!(text.contains("whatdoing (stalk)"), "{word}: {text}");
    }
}

#[test]
fn help_on_discord_says_what_is_off_as_a_slash_command_does() {
    let off = settings()
        .with_fun_commands(false)
        .with_auction_prices(false)
        .with_networth(false);
    let fun = "Fun commands are off. An admin can turn them on in /config.";
    let soopy = "Soopy commands are off. An admin can turn them on in /config.";
    for (word, title, text) in [
        ("fun", "Fun", fun),
        ("dice", "Dice", fun),
        (
            "ah",
            "Lowest BIN",
            "Auction prices are off. An admin can turn them on in /config.",
        ),
        (
            "cw",
            "Coleweight",
            "Coleweight is off. An admin can turn it on in /config.",
        ),
        ("soopy", "From Soopy", soopy),
        ("lbpos", "From Soopy", soopy),
        (
            "nw",
            "Networth",
            "Networth is off. An admin can turn it on in /config.",
        ),
    ] {
        assert_eq!(
            card_for(off.clone(), word),
            answer(title, text, RED),
            "{word}"
        );
    }
}

// The host's variable concerns nobody in the game.
#[test]
fn help_names_the_variable_of_a_switch_only_on_discord() {
    let source = Source::Env {
        var: "HYBRIDGE__COMMANDS__FUN".into(),
    };
    let locked =
        (settings().with_fun_commands(false)).with_sources(vec![(Key::FunCommands, source)]);
    let text = "Fun commands are off. Set by `HYBRIDGE__COMMANDS__FUN` on the host.";
    for (word, title) in [("fun", "Fun"), ("dice", "Dice")] {
        let typed = format!("!help {word}");
        assert_eq!(answer_in_game(locked.clone(), &typed), FUN_OFF, "{word}");
        assert_eq!(
            card_for(locked.clone(), word),
            answer(title, text, RED),
            "{word}"
        );
    }
}
