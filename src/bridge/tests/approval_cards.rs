// The card of a request for approval, while it is open and after each of its ends.
use super::approvals::{
    REQUEST, SECOND_OFFICER, kick_with_name_check, press_by, pressed, steve_an_officer,
    with_approval,
};
use super::ban_cards::{edits, posts};
use super::escaped_officer_names::ranked_steve_k;
use super::moderation::{KICKED, OFFICER, officer_slash, refusal_card};
use super::*;

const DEMOTED: &str = "[VIP] Steve was demoted from Officer to Member";

const DAY: Duration = Duration::from_secs(24 * 3600);

// An officer's command about Steve, and the texts of its card.
struct Command {
    written: &'static [&'static str],
    asks: &'static str,
    // Below the heading of the open card.
    facts: &'static str,
    // In `The kick of Steve`.
    noun: &'static str,
    // In `The request to kick Steve`.
    verb: &'static str,
    // Below the heading of each end.
    reason: &'static str,
    // Hypixel's answer. None for a ban, which Hypixel doesn't know.
    answer: Option<&'static str>,
    running: &'static str,
    done: &'static str,
    until: &'static str,
}

const KICK: Command = Command {
    written: &["kick", "Steve", "spam"],
    asks: "Kick Steve from the guild?",
    facts: "**Reason** · spam\n",
    noun: "kick",
    verb: "kick",
    reason: "**Reason for the kick** · spam\n",
    answer: Some(KICKED),
    running: "Kicking Steve",
    done: "Hybridge kicked [VIP] Steve from the guild",
    until: "",
};

const BAN: Command = Command {
    written: &["ban", "Steve", "griefing"],
    asks: "Ban Steve from the guild?",
    facts: "**Reason** · griefing\n",
    noun: "ban",
    verb: "ban",
    reason: "**Reason for the ban** · griefing\n",
    answer: None,
    running: "",
    done: "Hybridge banned Steve from the guild",
    until: "**Until** · No end\n",
};

const DEMOTE: Command = Command {
    written: &["demote", "Steve"],
    asks: "Demote Steve?",
    facts: "",
    noun: "demotion",
    verb: "demote",
    reason: "",
    answer: Some(DEMOTED),
    running: "Demoting Steve",
    done: "Hybridge demoted [VIP] Steve",
    until: "",
};

const COMMANDS: [Command; 5] = [
    KICK,
    BAN,
    Command {
        written: &["ban", "Steve", "griefing", "1 week"],
        facts: "**Reason** · griefing\n**Length** · 7 days\n",
        // 7 days after the approval, 4 seconds after the wall start.
        until: "**Until** · <t:1700604804:f>\n",
        ..BAN
    },
    DEMOTE,
    Command {
        written: &["setrank", "Steve", "Member"],
        asks: "Demote Steve to Member?",
        ..DEMOTE
    },
];

fn button(id: &str, label: &'static str, kind: ButtonKind) -> Button {
    Button {
        id: id.into(),
        label,
        kind,
        emoji: None,
        disabled: false,
    }
}

fn card(text: String, color: u32, buttons: Vec<Button>) -> Card {
    Card {
        head: Some(CardHead::Thumbnail(STEVE)),
        buttons,
        ..untitled(&text, color)
    }
}

fn edit(card: Card, enabled: bool) -> Action {
    Action::EditMessage {
        message: REQUEST,
        card,
        enabled,
        pings: Vec::new(),
    }
}

// The last card of a request, with the small line after `Requested by <@7>`.
fn ended(heading: &str, facts: &str, small: &str, color: u32) -> Action {
    let text = format!("### {heading}\n{facts}-# Requested by <@7>{small}");
    edit(card(text, color, vec![]), false)
}

const APPROVED: &str = " · Approved by <@9> <t:1700000004:R>";

fn running(command: &Command) -> Action {
    let text = format!(
        "### {}\n{}-# Requested by <@7>{APPROVED}",
        command.running, command.reason
    );
    edit(card(text, YELLOW, vec![]), true)
}

fn done(command: &Command) -> Action {
    let facts = format!("{}{}", command.reason, command.until);
    ended(command.done, &facts, APPROVED, RED)
}

// Steve is an Officer, and the officer with the ID 7 asks for the command.
fn asked(settings: Settings, command: &Command) -> (Core, Instant, u64, Vec<Action>) {
    let (mut core, now) = ready_core_with((settings, ranked_kept()));
    steve_an_officer(&mut core, now);
    let (id, actions) = match command.written {
        ["kick", player, _] => (800, kick_with_name_check(&mut core, player, 600, now)),
        [name, arguments @ ..] => {
            let asked = core.handle(officer_slash(name, arguments, "t1"), now);
            (600, asked)
        }
        [] => unreachable!(),
    };
    (core, now, id, actions)
}

// Discord named the message of the request, and the next line can go out.
fn open(settings: Settings, command: &Command) -> (Core, Instant, u64) {
    let (mut core, now, id, actions) = asked(settings, command);
    core.handle(posted(&actions, Some(REQUEST)), now);
    all_permissions(&mut core, now);
    let now = guild_info_answered(&mut core, now);
    (core, now, id)
}

fn answers(core: &mut Core, button: &str, id: u64, now: Instant) -> Vec<Action> {
    let press = press_by(
        &format!("{button}:{id}"),
        SECOND_OFFICER,
        OFFICER_ROLE,
        "b9",
    );
    core.handle(press, now)
}

fn is_over() -> Action {
    let over = refusal_card("This request already ended.");
    pressed("b9", Response::PrivateCard(over))
}

#[test]
fn a_request_shows_what_the_second_officer_decides_about() {
    for command in COMMANDS {
        let (_, _, id, actions) = asked(with_approval(), &command);
        let text = format!(
            "### {}\n{}Another officer has to approve this.\n-# Requested by <@7> · Expires <t:1700086402:R>",
            command.asks, command.facts
        );
        let buttons = vec![
            button(&format!("approve:{id}"), "Approve", ButtonKind::Green),
            button(&format!("deny:{id}"), "Deny", ButtonKind::Red),
        ];
        let request = untagged_post(Post::Card {
            channel: OFFICER_CHANNEL,
            card: card(text, YELLOW, buttons),
        });
        assert_eq!(posts(actions), [request], "{:?}", command.written);
    }
}

#[test]
fn a_denied_request_says_who_denied_it() {
    for command in COMMANDS {
        let (mut core, now, id) = open(with_approval(), &command);
        let denied = answers(&mut core, "deny", id, now);
        assert_eq!(denied[0], pressed("b9", Response::Unchanged));
        assert_eq!(
            edits(denied),
            [ended(
                &format!("The {} of Steve was denied", command.noun),
                command.reason,
                " · Denied by <@9> <t:1700000004:R>",
                RED
            )],
            "{:?}",
            command.written
        );
    }
}

#[test]
fn an_approved_request_shows_the_action_and_then_its_result() {
    for command in COMMANDS {
        let (mut core, now, id) = open(with_approval(), &command);
        let approved = answers(&mut core, "approve", id, now);
        assert_eq!(approved[0], pressed("b9", Response::Unchanged));
        let Some(answer) = command.answer else {
            assert_eq!(edits(approved), [done(&command)], "{:?}", command.written);
            continue;
        };
        assert_eq!(
            edits(approved),
            [running(&command)],
            "{:?}",
            command.written
        );
        let answered = core.handle(line(answer), now);
        assert_eq!(edits(answered), [done(&command)], "{:?}", command.written);
    }
}

#[test]
fn a_request_that_nobody_answers_says_so_on_its_card() {
    for command in COMMANDS {
        let (mut core, now, _, actions) = asked(with_approval(), &command);
        core.handle(posted(&actions, Some(REQUEST)), now);
        let early = core.handle(Event::Tick, now + DAY - Duration::from_secs(1));
        assert_eq!(edits(early), []);
        assert_eq!(
            edits(core.handle(Event::Tick, now + DAY)),
            [ended(
                &format!("The request to {} Steve expired", command.verb),
                command.reason,
                " · Expired <t:1700086402:R>",
                YELLOW
            )],
            "{:?}",
            command.written
        );
    }
}

fn kept_request(player_uuid: Option<PlayerUuid>, command: &str) -> Kept {
    Kept {
        pending_approvals: vec![PendingApproval {
            post: REQUEST,
            officer: OFFICER,
            command: command.into(),
            player_uuid,
        }],
        ..ranked_kept()
    }
}

#[test]
fn a_restart_ends_the_card_of_each_command_in_the_same_way() {
    for command in COMMANDS {
        let written = format!("/{}", command.written.join(" "));
        for player in [Some(STEVE), None] {
            let mut core = core_from((with_approval(), kept_request(player, &written)));
            let text = format!(
                "### This request ended\n**Command** · {written}\nThe bridge restarted, so the command did not run.\n-# Requested by <@7>"
            );
            let last = Card {
                head: player.map(CardHead::Thumbnail),
                ..untitled(&text, YELLOW)
            };
            assert_eq!(
                edits(core.handle(Event::Tick, Instant::now())),
                [edit(last, false)],
                "{written}"
            );
        }
    }
}

#[test]
fn an_end_from_before_discord_named_the_message_shows_once_it_does() {
    let (mut core, now, id, actions) = asked(with_approval(), &DEMOTE);
    assert_eq!(edits(answers(&mut core, "deny", id, now)), []);
    let denied = " · Denied by <@9> <t:1700000002:R>";
    assert_eq!(
        core.handle(posted(&actions, Some(REQUEST)), now),
        [ended("The demotion of Steve was denied", "", denied, RED)]
    );

    let (mut core, now, _, actions) = asked(with_approval(), &DEMOTE);
    assert_eq!(edits(core.handle(Event::Tick, now + DAY)), []);
    let expired = " · Expired <t:1700086402:R>";
    let heading = "The request to demote Steve expired";
    assert_eq!(
        core.handle(posted(&actions, Some(REQUEST)), now + DAY),
        [ended(heading, "", expired, YELLOW)]
    );

    // The name comes while Hypixel has not answered, and then only after its answer.
    for named_while_running in [true, false] {
        let (mut core, now, id, actions) = asked(with_approval(), &DEMOTE);
        let now = guild_info_sent(&mut core, now);
        assert_eq!(edits(answers(&mut core, "approve", id, now)), []);
        let named = posted(&actions, Some(REQUEST));
        if named_while_running {
            assert_eq!(core.handle(named, now), [running(&DEMOTE)]);
            assert_eq!(edits(core.handle(line(DEMOTED), now)), [done(&DEMOTE)]);
        } else {
            assert_eq!(edits(core.handle(line(DEMOTED), now)), []);
            assert_eq!(core.handle(named, now), [done(&DEMOTE)]);
        }
    }
}

#[test]
fn a_request_whose_message_was_deleted_ends_without_an_edit() {
    let deleted = || Event::MessagesDeleted(vec![REQUEST.message]);
    let (mut core, now, id) = open(with_approval(), &DEMOTE);
    core.handle(deleted(), now);
    assert_eq!(edits(answers(&mut core, "deny", id, now)), []);

    let (mut core, now, _) = open(with_approval(), &DEMOTE);
    core.handle(deleted(), now);
    let over = core.handle(Event::Tick, now + DAY);
    assert!(
        (over.iter()).any(|action| matches!(action, Action::DirectMessage { .. })),
        "{over:?}"
    );
    assert_eq!(edits(over), []);

    // Deleted while Hypixel has not answered.
    let (mut core, now, id) = open(with_approval(), &DEMOTE);
    answers(&mut core, "approve", id, now);
    assert_eq!(core.handle(deleted(), now), []);
    let answered = core.handle(line(DEMOTED), now);
    assert!(
        (answered.iter()).any(|action| matches!(action, Action::Audit { .. })),
        "{answered:?}"
    );
    assert_eq!(edits(answered), []);
}

#[test]
fn a_daily_limit_after_the_approval_fails_the_request() {
    let (mut core, now, id) = open(with_approval().with_kick_limit(Some(1)), &KICK);
    kick_with_name_check(&mut core, "Steve", 601, now);
    answers(&mut core, "approve", 801, now);
    let why = format!("{}**Why** · <@7> reached their daily limit.\n", KICK.reason);
    assert_eq!(
        edits(answers(&mut core, "approve", id, now)),
        [ended("The kick of Steve failed", &why, APPROVED, RED)]
    );
}

#[test]
fn a_refusal_after_the_approval_says_why() {
    // Steve left after the request.
    for command in [KICK, DEMOTE] {
        let (mut core, now, id) = open(with_approval(), &command);
        core.handle(line("[VIP] Steve left the guild!"), now);
        let facts = format!("{}**Why** · Steve is not in the guild.\n", command.reason);
        let heading = format!("The {} of Steve failed", command.noun);
        let approved = answers(&mut core, "approve", id, now);
        assert_eq!(edits(approved), [ended(&heading, &facts, APPROVED, RED)]);
    }
    // An admin banned Steve after the request.
    let (mut core, now, id) = open(with_approval(), &BAN);
    let mut admin = officer_slash("ban", &["Steve", "scam"], "t5");
    if let Event::SlashCommand(slash) = &mut admin {
        slash.roles = vec![NonZeroU64::new(ADMIN_ROLE).unwrap()];
    }
    core.handle(admin, now);
    let facts = format!("{}**Why** · Steve is already banned.\n", BAN.reason);
    assert_eq!(
        edits(answers(&mut core, "approve", id, now)),
        [ended("The ban of Steve failed", &facts, APPROVED, RED)]
    );
}

#[test]
fn a_refusal_by_hypixel_and_no_answer_keep_the_reason() {
    for command in [KICK, DEMOTE] {
        let (mut core, now, id) = open(with_approval(), &command);
        answers(&mut core, "approve", id, now);
        let refusal = "You do not have permission to use this command!";
        let facts = format!("{}**Why** · {refusal}\n", command.reason);
        let heading = format!("The {} of Steve failed", command.noun);
        assert_eq!(
            edits(core.handle(line(refusal), now)),
            [ended(&heading, &facts, APPROVED, RED)]
        );

        let (mut core, now, id) = open(with_approval(), &command);
        answers(&mut core, "approve", id, now);
        let heading = format!("Hypixel didn't answer the {} of Steve", command.noun);
        assert_eq!(
            edits(core.handle(Event::Tick, now + Duration::from_secs(60))),
            [ended(&heading, command.reason, APPROVED, YELLOW)]
        );
    }
}

// Hypixel can have run the line, so the card does not say that it failed.
#[test]
fn a_stop_before_hypixel_answers_ends_the_request_without_an_answer() {
    for command in [KICK, DEMOTE] {
        let (mut core, now, id) = open(with_approval(), &command);
        answers(&mut core, "approve", id, now);
        let heading = format!("Hypixel didn't answer the {} of Steve", command.noun);
        assert_eq!(
            edits(core.handle(Event::ShuttingDown(StopReason::Sigterm), now)),
            [ended(&heading, command.reason, APPROVED, YELLOW)]
        );
    }
}

// Steve lost ranks after the request, so the rank that demoted him before promotes him now.
#[test]
fn a_setrank_that_promotes_by_now_says_so() {
    let (mut core, now, id) = open(with_approval(), &COMMANDS[4]);
    answers(&mut core, "approve", id, now);
    let promoted = line("[VIP] Steve was promoted from Recruit to Member");
    assert_eq!(
        edits(core.handle(promoted, now)),
        [ended("Hybridge promoted [VIP] Steve", "", APPROVED, GREEN)]
    );
}

#[test]
fn a_late_press_answers_privately_and_leaves_the_card() {
    for label in ["denied", "running", "done", "expired"] {
        for button in ["approve", "deny"] {
            let (mut core, now, id) = open(with_approval(), &DEMOTE);
            match label {
                "denied" => drop(answers(&mut core, "deny", id, now)),
                "expired" => drop(core.handle(Event::Tick, now + DAY)),
                _ => drop(answers(&mut core, "approve", id, now)),
            }
            if label == "done" {
                core.handle(line(DEMOTED), now);
            }
            let now = now + Duration::from_secs(1);
            let late = answers(&mut core, button, id, now);
            assert_eq!(late[0], is_over(), "{label} {button}");
            let changes = |action: &Action| {
                matches!(action, Action::EditMessage { .. } | Action::SendInGame(_))
            };
            assert!(!late.iter().any(changes), "{label} {button}: {late:?}");
        }
    }
}

#[test]
fn a_press_at_the_end_of_the_24_hours_comes_too_late() {
    let (mut core, now, id, actions) = asked(with_approval(), &DEMOTE);
    core.handle(posted(&actions, Some(REQUEST)), now);
    let late = answers(&mut core, "approve", id, now + DAY);
    assert_eq!(late[0], is_over());
    let expired = " · Expired <t:1700086402:R>";
    let heading = "The request to demote Steve expired";
    assert_eq!(edits(late), [ended(heading, "", expired, YELLOW)]);
}

// While the bridge is offline, a kick can't run, and the request stays open.
#[test]
fn a_press_while_the_bridge_is_offline_leaves_the_request_open() {
    let (mut core, now, id) = open(with_approval(), &DEMOTE);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let pressed_offline = answers(&mut core, "approve", id, now);
    let offline = refusal_card("The bridge is not connected to Hypixel.");
    assert_eq!(
        pressed_offline[0],
        pressed("b9", Response::PrivateCard(offline))
    );
    assert_eq!(edits(pressed_offline), []);
    assert_eq!(edits(answers(&mut core, "deny", id, now)).len(), 1);
}

#[test]
fn a_request_escapes_the_name_and_the_reason() {
    let (mut core, now) = ranked_steve_k(with_approval());
    let asked = core.handle(officer_slash("ban", &["_Steve_K_", "*spam*"], "t1"), now);
    let shown = posts(asked);
    let [
        Action::Post {
            post: Post::Card { card, .. },
            ..
        },
    ] = &shown[..]
    else {
        panic!("{shown:?}");
    };
    let text = "### Ban \\_Steve\\_K\\_ from the guild?\n**Reason** · \\*spam\\*\n";
    assert!(card.sections[0].starts_with(text), "{card:?}");
}
