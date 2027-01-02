use super::motd::{
    after, answer_steps, changed, edited, feed, motd_entry, motd_list, not_saved, page_text, submit,
};
use super::*;

#[test]
fn a_save_stops_when_the_motd_changed_in_the_game() {
    let (mut core, now) = settled_core();
    let saving = submit(&mut core, &["Welcome!"], "Welcome!\nBe nice", now);
    assert!(saving.contains(&Action::SendInGame("g motd list".into())));
    // The MOTD list edited the page, and the next edit can come 2 seconds later.
    let read = feed(
        &mut core,
        &motd_list(&["Welcome!", "Event at 8"]),
        after(now, 2),
    );
    let shown = page_text(edited(&read));
    assert!(
        shown.contains("```\n1. Welcome!\n2. Event at 8\n```"),
        "{shown}"
    );
    assert!(
        shown.contains("Someone changed the MOTD in the game meanwhile, so nothing was saved."),
        "{shown}"
    );
    assert_eq!(sends_over_time(&mut core, read, after(now, 2)), []);
}

#[test]
fn a_save_writes_only_what_changed_or_every_line_after_a_removal_or_a_move() {
    // A label, the MOTD in the game, the form's text, the lines that the save sends, and their
    // replies.
    type Case = (
        &'static str,
        &'static [&'static str],
        &'static str,
        &'static [&'static str],
        &'static [&'static str],
    );
    let cases: [Case; 4] = [
        (
            "a changed line and a new line",
            &["Welcome!", "Be nice"],
            "Welcome!\nBe nicer\nEvent at 8",
            &["g motd set 2 Be nicer", "g motd add Event at 8"],
            &["Set line #2 to 'Be nicer'!", "Set line #3 to 'Event at 8'!"],
        ),
        (
            "captured: a new line, with the reply in a dashed frame",
            &[],
            "Hello from Discord",
            &["g motd add Hello from Discord"],
            &[
                "Set line #1 to 'Hello from Discord'!\n-----------------------------------------------------",
            ],
        ),
        (
            "a removed line",
            &["Welcome!", "Be nice"],
            "Be nice",
            &["g motd clear", "g motd add Be nice"],
            &["Cleared Guild MOTD", "Set line #1 to 'Be nice'!"],
        ),
        (
            "a moved line",
            &["Welcome!", "Be nice"],
            "Be nice\nWelcome!",
            &["g motd clear", "g motd add Be nice", "g motd add Welcome!"],
            &[
                "Cleared Guild MOTD",
                "Set line #1 to 'Be nice'!",
                "Set line #2 to 'Welcome!'!",
            ],
        ),
    ];
    for (label, old, new, lines, replies) in cases {
        let (mut core, now) = settled_core();
        submit(&mut core, old, new, now);
        feed(&mut core, &motd_list(old), after(now, 1));
        let (sent, actions) = answer_steps(&mut core, replies, after(now, 1));
        assert_eq!(sent, lines, "{label}");
        assert!(
            page_text(edited(&actions)).contains("✅ Saved the MOTD."),
            "{label}"
        );
    }
}

#[test]
fn one_audit_entry_shows_the_motd_before_and_after() {
    let (mut core, now) = settled_core();
    submit(&mut core, &["Welcome!"], "Welcome!\nBe nice", now);
    feed(&mut core, &motd_list(&["Welcome!"]), after(now, 1));
    let (_, actions) = answer_steps(&mut core, &["Set line #2 to 'Be nice'!"], after(now, 1));
    assert_eq!(
        motd_entry(&actions),
        changed(&[
            ("Before", "```\n1. Welcome!\n```"),
            ("After", "```\n1. Welcome!\n2. Be nice\n```"),
            ("By", "<@7>"),
        ])
    );
}

#[test]
fn a_step_without_an_answer_stops_the_save() {
    let (mut core, now) = settled_core();
    submit(&mut core, &["Welcome!"], "Welcome!\nBe nice", now);
    feed(&mut core, &motd_list(&["Welcome!"]), after(now, 1));
    assert_eq!(
        sends(core.handle(Event::Tick, after(now, 2))),
        [Action::SendInGame("g motd add Be nice".into())]
    );
    let actions = core.handle(Event::Tick, after(now, 12));
    let shown = page_text(edited(&actions));
    assert!(
        shown.contains(
            "⚠️ These lines didn't save. Hypixel said: Hypixel did not answer.\n- Line 2: Be nice"
        ),
        "{shown}"
    );
    assert_eq!(
        motd_entry(&actions),
        not_saved(&[
            ("Before", "```\n1. Welcome!\n```"),
            ("After", "```\n1. Welcome!\n```"),
            ("By", "<@7>"),
            ("Reason", "Hypixel did not answer."),
        ])
    );
}

#[test]
fn a_refusal_partway_lists_the_lines_that_did_not_save() {
    let (mut core, now) = settled_core();
    submit(
        &mut core,
        &["Welcome!"],
        "Welcome!\nBe nice\nEvent at 8",
        now,
    );
    feed(&mut core, &motd_list(&["Welcome!"]), after(now, 1));
    let refused = "The Guild MOTD can only be 9 lines!";
    let (sent, actions) = answer_steps(
        &mut core,
        &["Set line #2 to 'Be nice'!", refused],
        after(now, 1),
    );
    assert_eq!(sent, ["g motd add Be nice", "g motd add Event at 8"]);
    let shown = page_text(edited(&actions));
    assert!(
        shown.contains(&format!(
            "⚠️ These lines didn't save. Hypixel said: {refused}\n- Line 3: Event at 8"
        )),
        "{shown}"
    );
    assert!(
        shown.contains("```\n1. Welcome!\n2. Be nice\n```"),
        "{shown}"
    );
    assert_eq!(
        motd_entry(&actions),
        not_saved(&[
            ("Before", "```\n1. Welcome!\n```"),
            ("After", "```\n1. Welcome!\n2. Be nice\n```"),
            ("By", "<@7>"),
            ("Reason", refused),
        ])
    );
}

// Staff choose the words of the MOTD, and Hypixel repeats them in its list of the MOTD and in its
// answer to a saved line.
const READ_AS_NEWS: [&str; 4] = [
    "Say hi to Bob who joined the guild!",
    "Steve left the guild!",
    "Alex has muted banana for fun",
    "Bob has invited you to join their guild, Foxes",
];

#[test]
fn a_motd_line_that_reads_as_a_notification_is_listed_and_saved() {
    for text in READ_AS_NEWS {
        let (mut core, now) = settled_core();
        let old = [text, "Be nice"];
        let mut actions = submit(&mut core, &old, &format!("Be nice\n{text}"), now);
        actions.extend(feed(&mut core, &motd_list(&old), after(now, 1)));
        let replies = [
            "Cleared Guild MOTD",
            "Set line #1 to 'Be nice'!",
            &format!("Set line #2 to '{text}'!"),
        ];
        let (_, saved) = answer_steps(&mut core, &replies, after(now, 1));
        actions.extend(saved);
        let page = page_text(edited(&actions));
        assert!(page.contains("✅ Saved the MOTD."), "{text}: {page}");
        let before = ("Before".into(), format!("```\n1. {text}\n2. Be nice\n```"));
        assert!(motd_entry(&actions).2.contains(&before), "{actions:?}");
        assert!(
            !(actions.iter()).any(|action| matches!(action, Action::PostCard { .. })),
            "{actions:?}"
        );
    }
}

#[test]
fn a_line_that_repeats_the_motd_is_no_notification() {
    // Whether the trace names a player, the log does, and the bridge acts on the line.
    let told = |note: &TraceNote, actions: &[Action]| {
        let logged = (actions.iter()).any(|action| matches!(action, Action::LogPlayer(_)));
        let acted = (actions.iter())
            .any(|action| !matches!(action, Action::LogUnhandled { .. } | Action::LogPlayer(_)));
        (note.player.is_some(), logged, acted)
    };
    let mut cases = vec![("Steve left the guild!".to_string(), (true, true, true))];
    for text in READ_AS_NEWS {
        cases.push((format!("| 1. {text}"), (false, false, false)));
        cases.push((format!("Set line #1 to '{text}'!"), (false, false, false)));
    }
    for (text, news) in cases {
        let (mut core, now) = settled_core_with(knows_steve());
        let (actions, note) = core.handle_traced(line(&text), now);
        assert_eq!(told(&note, &actions), news, "{text}: {actions:?}");
    }
}
