use super::escaped_officer_names::{admin_slash, ranked_steve_k, steve_named};
use super::head_emojis::{head, listed, uploaded};
use super::invites::{INVITED, prefix_invite};
use super::member_card_buttons::{officer_presses, steve_picked};
use super::moderation::{
    officer_slash, press, question, refusal_card, refused_officer, result, said, slash_interaction,
    submit, updated,
};
use super::panel::text;
use super::rank_limits::slash_as;
use super::*;

const PROMOTED: &str = "[VIP] Steve was promoted from Member to Officer";

// Steve's head as it stands inside a line.
fn inline_head() -> String {
    head(STEVE, 77).replace('\u{2002}', " ")
}

fn with_head(mut core: Core, now: Instant) -> (Core, Instant) {
    core.handle(listed(&[(STEVE.as_str(), 77)]), now);
    (core, now)
}

// The answer to the officer once Hypixel replied, after the question if the command asks one.
fn outcome(core: &mut Core, command: &str, arguments: &[&str], reply: &str, now: Instant) -> Card {
    let mut asked = core.handle(admin_slash(command, arguments, "t1"), now);
    if command == "kick" {
        core.handle(press("confirm:600", "b1"), now);
        asked = core.handle(submit(arguments[0]), now);
    }
    sends_over_time(core, asked, now);
    let answered = core.handle(line(reply), now + Duration::from_secs(5));
    let answer = answered.iter().find_map(|action| match action {
        Action::EditResponse { card, .. } => Some(card.clone()),
        _ => None,
    });
    answer.unwrap_or_else(|| panic!("{command}: {answered:?}"))
}

// Each reply names the player with and without a Hypixel rank. The head stands before the name.
#[test]
fn a_success_says_what_hybridge_did_to_the_player() {
    let rows: [(&str, &[&str], &str, &str, u32); 7] = [
        (
            "mute",
            &["_Steve_K_", "90m"],
            "[MVP+] TIDEWATERRRRRRRR has muted {} for 1h 30m",
            "Hybridge muted {} for 1 hour and 30 minutes.",
            RED,
        ),
        (
            "unmute",
            &["_Steve_K_"],
            "[MVP+] TIDEWATERRRRRRRR has unmuted {}",
            "Hybridge unmuted {}.",
            GREEN,
        ),
        (
            "promote",
            &["_Steve_K_"],
            "{} was promoted from Member to Officer",
            "Hybridge promoted {} from Member to Officer.",
            GREEN,
        ),
        (
            "demote",
            &["_Steve_K_"],
            "{} was demoted from Officer to Member",
            "Hybridge demoted {} from Officer to Member.",
            RED,
        ),
        (
            "setrank",
            &["_Steve_K_", "Officer"],
            "{} was promoted from Member to Officer",
            "Hybridge promoted {} from Member to Officer.",
            GREEN,
        ),
        (
            "setrank",
            &["_Steve_K_", "Member"],
            "{} was demoted from Officer to Member",
            "Hybridge demoted {} from Officer to Member.",
            RED,
        ),
        (
            "kick",
            &["_Steve_K_", "spam"],
            "{} was kicked from the guild by [MVP+] TIDEWATERRRRRRRR!",
            "Hybridge kicked {} from the guild.",
            RED,
        ),
    ];
    for (command, arguments, reply, shown, color) in rows {
        for rank in ["", "[VIP] "] {
            let (core, now) = ranked_steve_k(settings());
            let (mut core, now) = with_head(core, now);
            let reply = reply.replace("{}", &format!("{rank}_Steve_K_"));
            let name = format!("{}**{rank}\\_Steve\\_K\\_**", inline_head());
            assert_eq!(
                outcome(&mut core, command, arguments, &reply, now),
                said(&shown.replace("{}", &name), color),
                "{command}: {reply}"
            );
        }
    }
}

#[test]
fn an_invite_and_an_accept_say_what_hybridge_did_to_the_player() {
    let rows = [
        (
            "invite",
            "You invited {} to your guild. They have 5 minutes to accept.",
            "Hybridge invited {}. They have 5 minutes to accept.",
        ),
        (
            "invite",
            "You sent an offline invite to {}! They will have 5 minutes to accept once they come online!",
            "Hybridge invited {}, but they're offline. They have 5 minutes to accept after they log in.",
        ),
        (
            "accept",
            "{} joined the guild!",
            "Hybridge accepted {} into the guild.",
        ),
    ];
    for (command, reply, shown) in rows {
        for rank in ["", "[VIP] "] {
            let (core, now) = settled_core_with(steve_named("_Steve_K_"));
            let (mut core, now) = with_head(core, now);
            let reply = reply.replace("{}", &format!("{rank}_Steve_K_"));
            let name = format!("{}**{rank}\\_Steve\\_K\\_**", inline_head());
            assert_eq!(
                outcome(&mut core, command, &["_Steve_K_"], &reply, now),
                said(&shown.replace("{}", &name), GREEN),
                "{command}: {reply}"
            );
        }
    }
}

// Hypixel changed these lines, so the words of Hybridge could say something wrong.
#[test]
fn a_success_in_an_unknown_form_shows_as_it_came() {
    let rows: [(&str, &[&str], &str, &str, u32); 3] = [
        (
            "promote",
            &["Steve"],
            "[VIP] Steve was promoted from Member, now *Officer*",
            "[VIP] Steve was promoted from Member, now \\*Officer\\*",
            GREEN,
        ),
        (
            "mute",
            &["Steve", "1h"],
            "[MVP+] TIDEWATERRRRRRRR has muted [VIP] Steve for a while",
            "[MVP+] TIDEWATERRRRRRRR has muted [VIP] Steve for a while",
            RED,
        ),
        (
            "unmute",
            &["Steve"],
            "[MVP+] TIDEWATERRRRRRRR has unmuted [VIP] Steve early",
            "[MVP+] TIDEWATERRRRRRRR has unmuted [VIP] Steve early",
            GREEN,
        ),
    ];
    for (command, arguments, reply, shown, color) in rows {
        let (mut core, now) = ranked_core_with(ranked_kept());
        assert_eq!(
            outcome(&mut core, command, arguments, reply, now),
            said(shown, color),
            "{command}"
        );
    }
}

#[test]
fn a_refusal_shows_the_head_before_the_name() {
    let steve = format!("{}**Steve**", inline_head());
    let (core, now) = ranked_core_with(ranked_kept());
    let (mut core, now) = with_head(core, now);
    let refused = outcome(
        &mut core,
        "mute",
        &["Steve", "1h"],
        "You cannot mute a guild member with a higher guild rank!",
        now,
    );
    let text = format!(
        "Hybridge can't mute {steve}, because their guild rank is higher than the rank of the bridge account."
    );
    assert_eq!(refused, refusal_card(&text));
    let actions = core.handle(officer_slash("invite", &["Steve"], "t2"), now);
    let card = refusal_card(&format!("{steve} is already in the guild."));
    assert!(
        actions.contains(&Action::Respond {
            interaction: slash_interaction("t2"),
            response: Response::PrivateCard(card),
        }),
        "{actions:?}"
    );
}

#[test]
fn an_unban_without_the_right_gets_the_refusal_of_the_other_commands() {
    for command in ["ban", "unban"] {
        let (mut core, now) = ready_core();
        let actions = core.handle(slash_as(command, &["Steve", "spam"], &[]), now);
        let text = format!("Only officers can use /{command}.");
        assert_eq!(actions[0], refused_officer(&text), "{command}");
    }
}

#[test]
fn an_answer_does_not_wait_for_a_head_and_gets_no_edit() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(listed(&[]), now);
    core.handle(officer_slash("promote", &["Steve"], "t1"), now);
    let answered = core.handle(line(PROMOTED), now);
    let text = "Hybridge promoted **[VIP] Steve** from Member to Officer.";
    assert!(
        answered.contains(&result(slash_interaction("t1"), text, GREEN)),
        "{answered:?}"
    );
    let later = core.handle(uploaded(STEVE, Some(77)), now);
    assert!(
        !later
            .iter()
            .any(|action| matches!(action, Action::EditResponse { .. })),
        "{later:?}"
    );
}

#[test]
fn a_command_with_the_prefix_gets_the_same_answer() {
    let (core, now) = settled_core_with(steve_named("Steve"));
    let (mut core, now) = with_head(core, now);
    core.handle(prefix_invite("Steve", &[OFFICER_ROLE]), now);
    let answered = core.handle(line(INVITED), now);
    let text = format!(
        "Hybridge invited {}**[VIP] Steve**. They have 5 minutes to accept.",
        inline_head()
    );
    assert!(
        answered.iter().any(
            |action| matches!(action, Action::Reply { card, .. } if *card == said(&text, GREEN))
        ),
        "{answered:?}"
    );
}

// The card has the large head already, and a panel can't show the small one.
#[test]
fn the_member_card_shows_the_answer_without_a_head() {
    let (core, now) = ranked_core_with(ranked_kept());
    let (mut core, now) = with_head(core, now);
    let later = steve_picked(&mut core, now);
    officer_presses(&mut core, "promote", later);
    let answered = core.handle(line(PROMOTED), later + Duration::from_secs(2));
    let panel = answered.iter().find_map(|action| match action {
        Action::EditPanel { panel, .. } => Some(text(panel)),
        _ => None,
    });
    let panel = panel.unwrap_or_else(|| panic!("{answered:?}"));
    assert!(
        panel.ends_with("\nHybridge promoted **[VIP] Steve** from Member to Officer."),
        "{panel}"
    );
}

// A command that asks first. The question runs the command `asked`, which differs for the kick after a
// ban.
struct Asks {
    command: &'static str,
    arguments: &'static [&'static str],
    asked: &'static str,
    button: &'static str,
    text: String,
    cancelled: String,
}

// Each question with its cancelled and expired text. The buttons name the command, so a late
// press also says which one to run after the question is gone.
#[test]
fn each_question_says_what_was_cancelled_and_what_to_run_again() {
    let steve = format!("{}**Steve**", inline_head());
    let rows = [
        Asks {
            command: "kick",
            arguments: &["Steve", "spam"],
            asked: "kick",
            button: "Kick",
            text: format!("Do you want to kick {steve} from the guild?\n**Reason** · spam"),
            cancelled: format!("the kick of {steve}"),
        },
        Asks {
            command: "ban",
            arguments: &["Steve", "spam"],
            asked: "kick",
            button: "Kick",
            text: format!(
                "Hybridge banned {steve}, but they're still in the guild. Do you want to kick them now?\n**Reason** · spam"
            ),
            cancelled: format!("the kick of {steve}"),
        },
        Asks {
            command: "leave",
            arguments: &[],
            asked: "leave",
            button: "Leave",
            text: "Leave **Quiet Harbor Lanterns**? Guild chat stops until the bridge account joins a guild again.".into(),
            cancelled: "leaving **Quiet Harbor Lanterns**".into(),
        },
        Asks {
            command: "logout",
            arguments: &[],
            asked: "logout",
            button: "Log out",
            text: "Log out **Bridgy**? Guild chat stops until someone logs in with the new link."
                .into(),
            cancelled: "the logout of **Bridgy**".into(),
        },
    ];
    for row in rows {
        let Asks {
            command,
            arguments,
            asked,
            button,
            text,
            cancelled,
        } = row;
        let ask = || {
            let (core, now) = ranked_core_with(ranked_kept());
            let (mut core, now) = with_head(core, now);
            if command == "logout" {
                core.handle(account_login("Bridgy"), now);
            }
            let actions = core.handle(admin_slash(command, arguments, "t1"), now);
            (core, now, actions)
        };
        let (mut core, now, actions) = ask();
        assert_eq!(
            actions[0],
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::PrivateCard(question(600, asked, button, &text)),
            },
            "{command}"
        );
        let cancel = core.handle(press(&format!("cancel:600:{asked}"), "b1"), now);
        let text = format!("You cancelled {cancelled}.");
        assert_eq!(cancel[0], updated(said(&text, YELLOW)), "{command}");

        let again = format!("This question expired. Run `/{asked}` again.");
        let expired = updated(refusal_card(&again));
        let (mut core, now, _) = ask();
        let confirm = format!("confirm:600:{asked}");
        let late = now + Duration::from_secs(60);
        let at_the_end = core.handle(press(&confirm, "b1"), late);
        assert_eq!(at_the_end[0], expired, "{command}");
        let (mut core, now, _) = ask();
        let late = now + Duration::from_secs(60);
        core.handle(Event::Tick, late);
        let after_it = core.handle(press(&confirm, "b1"), late);
        assert_eq!(after_it, [expired], "{command}");
    }
}

// Discord still shows the form that an officer opened right before the question expired.
#[test]
fn a_name_typed_after_the_question_expired_names_the_command() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    core.handle(press("confirm:600:kick", "b1"), now);
    core.handle(Event::Tick, now + Duration::from_secs(60));
    let mut form = submit("Steve");
    if let Event::Press(press) = &mut form {
        press.control = "check:600:kick".into();
    }
    let late = core.handle(form, now + Duration::from_secs(61));
    let card = refusal_card("This question expired. Run `/kick` again.");
    assert!(
        matches!(&late[..], [Action::Respond { response: Response::UpdateCard(shown), .. }] if *shown == card),
        "{late:?}"
    );
}
