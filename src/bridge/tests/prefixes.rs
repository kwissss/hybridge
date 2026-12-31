use super::fun::steve_types;
use super::panel::{open, panel_press};
use super::*;

// The signs that a prefix can be.
const SIGNS: &str = "!?.-+$%&=*_~>";

#[test]
fn the_form_of_a_prefix_takes_one_of_the_signs() {
    let setting = "commands.prefix";
    let submitted = |text: &str| {
        // The form saves no value that the setting has already.
        let start = settings().with_command_prefix("before".into());
        let (mut core, now) = ready_core_with(start);
        open(&mut core, now);
        core.handle(panel_press(&format!("text:{setting}"), &[text], "b1"), now)
    };
    for sign in SIGNS.chars() {
        let actions = submitted(&sign.to_string());
        let saved = actions.iter().find_map(|action| match action {
            Action::SaveSetting(change) => Some(change),
            _ => None,
        });
        let saved = saved.unwrap_or_else(|| panic!("{setting} {sign}: {actions:?}"));
        // The store keeps no default.
        let default = sign == '!';
        let kept = (!default).then(|| sign.to_string());
        assert_eq!((saved.setting.as_str(), &saved.new), (setting, &kept));
    }
    for text in ["hb!", "!!", "a", "/", "@", "#", ",", "|", "`", "§", " ", ""] {
        let actions = submitted(text);
        let [
            Action::Respond {
                response: Response::PrivateCard(card),
                ..
            },
        ] = actions.as_slice()
        else {
            panic!("{setting} {text:?}: {actions:?}");
        };
        assert_eq!(
            card_text(card),
            "Use one of these signs: ! ? . - + $ % & = * _ ~ >",
            "{setting} {text:?}"
        );
    }
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let actions = core.handle(panel_press(&format!("form:{setting}"), &[], "b1"), now);
    let [
        Action::PanelRespond {
            response: PanelResponse::Form { fields, .. },
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{setting}: {actions:?}");
    };
    assert_eq!(fields[0].label, "One of ! ? . - + $ % & = * _ ~ >");
    assert_eq!(fields[0].max_length, 1);
}

#[test]
fn a_command_with_each_sign_answers_from_the_game_and_from_discord() {
    for sign in SIGNS.chars() {
        let start = || (settings().with_command_prefix(sign.into()), knows_steve());
        let typed = format!("{sign}boop");
        let hint = format!("Name a player, for example {sign}boop PolarBlunk.");
        let (mut core, now) = settled_core_with(start());
        let actions = core.handle(steve_types(&typed), now);
        let sent = sends_over_time(&mut core, actions, now);
        assert_eq!(sent, [gc(&hint)], "{sign}");

        let (mut core, now) = settled_core_with(start());
        let actions = core.handle(discord("Alice", &typed), now);
        let sent = sends_over_time(&mut core, actions, now);
        assert_eq!(sent, [gc(&format!("Alice: {typed}")), gc(&hint)], "{sign}");
    }
}

// No prefix but the command prefix starts a command, so the second line gets no cooldown either.
#[test]
fn a_line_with_another_prefix_is_plain_chat_from_the_game_and_from_discord() {
    let (mut core, now) = settled_core_with(starting_cores::linked_steve());
    for text in ["-nw Refraction", "-nw PolarBlunk"] {
        let actions = core.handle(steve_types(text), now);
        let post = chat_post(
            GUILD_CHANNEL,
            said_card("Steve", GRAY, &[text]),
            Chat::Guild,
            1,
        );
        assert_eq!(untagged(without_last_seen(actions)), [post], "{text}");
    }

    let (mut core, now) = settled_core_with(starting_cores::linked_steve());
    // The send queue holds a line until the game shows the one before.
    for (second, text) in [(0, "-nw Refraction"), (10, "-nw PolarBlunk")] {
        let at = now + Duration::from_secs(second);
        let actions = core.handle(discord("Alice", text), at);
        assert_eq!(actions, [gc(&format!("Alice: {text}"))], "{text}");
        let shown = format!("Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Alice: {text}");
        let relayed = [Action::RelayedToGame(Chat::Guild)];
        assert_eq!(core.handle(line(&shown), at), relayed, "{text}");
    }
}
