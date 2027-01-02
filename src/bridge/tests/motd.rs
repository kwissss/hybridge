use super::moderation::officer_slash;
use super::panel::{PANEL, member_press};
use super::*;

#[test]
fn the_motd_commands_are_gone() {
    let cases: [(&str, &[&str]); 6] = [
        ("slow", &["g slow"]),
        ("motd add", &[]),
        ("motd set", &[]),
        ("motd clear", &[]),
        ("motd list", &[]),
        ("motd preview", &[]),
    ];
    for (name, sent) in cases {
        let (mut core, now) = settled_core();
        let actions = core.handle(officer_slash(name, &["1", "Welcome!"], "t1"), now);
        let sent: Vec<Action> = sent
            .iter()
            .map(|line| Action::SendInGame((*line).into()))
            .collect();
        assert_eq!(sends(actions), sent, "{name}");
    }
}

pub(super) fn officer(control: &str, values: &[&str], token: &str) -> Event {
    let control = format!("cfg:{PANEL}:{control}");
    member_press(&control, values, &[OFFICER_ROLE], false, token)
}

pub(super) fn open_page(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(
        member_press("open:motd", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    )
}

// Captured from Hypixel's /g motd list on a guild without a MOTD.
const NO_MOTD: &str = "You do not have a MOTD! Use /guild motd add to add one!";

// In the shape of the captured "| 1. Hello from Discord" under its framed title.
pub(super) fn motd_list(lines: &[&str]) -> Vec<String> {
    if lines.is_empty() {
        return vec![NO_MOTD.into()];
    }
    let mut list = vec!["----------  Guild: Message Of The Day (Preview)  ----------".to_string()];
    for (index, text) in lines.iter().enumerate() {
        list.push(format!("| {}. {text}", index + 1));
    }
    list.push("-----------------------------------------------------".into());
    list
}

pub(super) fn feed(core: &mut Core, lines: &[String], now: Instant) -> Vec<Action> {
    lines
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect()
}

pub(super) fn page_text(panel: &Panel) -> String {
    let texts: Vec<&str> = panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    texts.join("\n")
}

// The page as the last edit shows it.
pub(super) fn edited(actions: &[Action]) -> &Panel {
    actions
        .iter()
        .rev()
        .find_map(|action| match action {
            Action::EditPanel { panel, .. } => Some(panel),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no edited panel: {actions:?}"))
}

pub(super) fn refusal(actions: &[Action]) -> String {
    match actions {
        [
            Action::Respond {
                response: Response::PrivateCard(card),
                ..
            },
        ] => card_text(card),
        other => panic!("no private refusal: {other:?}"),
    }
}

pub(super) fn after(now: Instant, seconds: u64) -> Instant {
    now + Duration::from_secs(seconds)
}

// The page shows `old`, and the officer saves `new` from its form.
pub(super) fn submit(core: &mut Core, old: &[&str], new: &str, now: Instant) -> Vec<Action> {
    open_page(core, now);
    feed(core, &motd_list(old), now);
    core.handle(officer("motd:edit", &[], "b1"), after(now, 1));
    core.handle(officer("motd:save", &[new], "f1"), after(now, 1))
}

// Each second the bridge sends the next step of the save, and Hypixel answers it. A last tick
// comes after the 2 seconds between edits of the page.
pub(super) fn answer_steps(
    core: &mut Core,
    replies: &[&str],
    now: Instant,
) -> (Vec<String>, Vec<Action>) {
    let (mut sent, mut actions) = (Vec::new(), Vec::new());
    let mut last = 1;
    for (second, reply) in (2..).zip(replies) {
        let at = after(now, second);
        for action in core.handle(Event::Tick, at) {
            match action {
                Action::SendInGame(line) => sent.push(line),
                other => actions.push(other),
            }
        }
        actions.extend(core.handle(line(reply), at));
        last = second;
    }
    actions.extend(core.handle(Event::Tick, after(now, last + 2)));
    (sent, actions)
}

// The one entry about a save, at any time: its icon and header, its color, and its facts.
pub(super) fn motd_entry(actions: &[Action]) -> (String, u32, Vec<(String, String)>) {
    let entries: Vec<&Card> = (actions.iter())
        .filter_map(|action| match action {
            Action::Audit { card, .. } => Some(card),
            _ => None,
        })
        .collect();
    let [card] = entries.as_slice() else {
        panic!("not one audit entry: {actions:?}");
    };
    assert_eq!(card.sections.len(), 3, "{card:?}");
    (
        card.sections[0].clone(),
        card.color.unwrap(),
        facts_of(card),
    )
}

pub(super) fn changed(facts: &[(&str, &str)]) -> (String, u32, Vec<(String, String)>) {
    (format!("📝{GAP}**MOTD changed**"), YELLOW, owned(facts))
}

pub(super) fn not_saved(facts: &[(&str, &str)]) -> (String, u32, Vec<(String, String)>) {
    (format!("❌{GAP}**MOTD not saved**"), RED, owned(facts))
}

fn owned(facts: &[(&str, &str)]) -> Vec<(String, String)> {
    (facts.iter())
        .map(|&(label, value)| (label.into(), value.into()))
        .collect()
}

#[test]
fn the_page_reads_the_motd_and_shows_its_lines() {
    let (mut core, now) = settled_core();
    let opened = open_page(&mut core, now);
    let Some(Action::PanelRespond {
        response: PanelResponse::Open(panel),
        ..
    }) = opened.first()
    else {
        panic!("{opened:?}");
    };
    assert!(page_text(panel).contains("Reading the MOTD from Hypixel…"));
    assert!(opened.contains(&Action::SendInGame("g motd list".into())));
    // Captured from Hypixel's /g motd list.
    let list = [
        "----------  Guild: Message Of The Day (Preview)  ----------",
        "| 1. Hello from Discord",
        "-----------------------------------------------------",
    ];
    let shown: Vec<Action> = list
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    let panel = edited(&shown);
    assert!(
        page_text(panel).contains("```\n1. Hello from Discord\n```"),
        "{panel:?}"
    );
    assert!(
        panel.blocks.contains(&Block::Section {
            text: "**Edit MOTD**\nChanges the guild's MOTD now.".into(),
            button: PanelButton {
                id: format!("cfg:{PANEL}:motd:edit"),
                label: "Edit".into(),
                style: Style::Secondary,
                disabled: false,
            },
        }),
        "{panel:?}"
    );
    assert!(
        panel.blocks.contains(&Block::Section {
            text: "**Schedule MOTD**\nShows a MOTD for a set time, then puts the old one back."
                .into(),
            button: PanelButton {
                id: format!("cfg:{PANEL}:motd:schedule"),
                label: "Schedule".into(),
                style: Style::Secondary,
                disabled: false,
            },
        }),
        "{panel:?}"
    );
}

#[test]
fn a_guild_without_a_motd_shows_none_and_offers_to_set_one() {
    for reply in [NO_MOTD, "You do not have a MOTD!"] {
        let (mut core, now) = settled_core();
        open_page(&mut core, now);
        let shown = core.handle(line(reply), now);
        let panel = edited(&shown);
        let text = page_text(panel);
        assert!(
            text.contains("The guild has no MOTD yet."),
            "{reply}: {text}"
        );
        assert!(!text.contains("Hypixel did not list"), "{reply}: {text}");
        assert!(
            panel.blocks.contains(&Block::Section {
                text: "**Set MOTD**\nChanges the guild's MOTD now.".into(),
                button: PanelButton {
                    id: format!("cfg:{PANEL}:motd:edit"),
                    label: "Set".into(),
                    style: Style::Secondary,
                    disabled: false,
                },
            }),
            "{reply}: {panel:?}"
        );
    }
}

#[test]
fn the_form_holds_the_lines_one_per_line() {
    let (mut core, now) = settled_core();
    open_page(&mut core, now);
    feed(&mut core, &motd_list(&["Welcome!", "Be nice"]), now);
    assert_eq!(
        core.handle(officer("motd:edit", &[], "b1"), now),
        [Action::PanelRespond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b1".into(),
            },
            response: PanelResponse::Form {
                id: format!("cfg:{PANEL}:motd:save"),
                title: "MOTD".into(),
                fields: vec![FormField {
                    label: "One line each, at most 9 lines".into(),
                    value: "Welcome!\nBe nice".into(),
                    long: true,
                    max_length: 4000,
                    required: false,
                }],
            },
        }]
    );
}

#[test]
fn the_form_refuses_more_than_9_lines_and_lines_too_long_after_the_filter() {
    let ten = (1..=10)
        .map(|number| format!("Line {number}"))
        .collect::<Vec<_>>()
        .join("\n");
    // "badword" becomes "[censored]", 3 characters longer.
    let filtered = format!("{} badword", "a".repeat(232));
    let cases = [
        (
            ten,
            Some("The MOTD can have at most 9 lines. This one has 10."),
        ),
        (
            format!("Hi\n{}", "a".repeat(243)),
            Some(
                "These lines are too long after the filter: 2. A line fits 242 characters, and letters such as é count as more than one.",
            ),
        ),
        (
            filtered,
            Some(
                "These lines are too long after the filter: 1. A line fits 242 characters, and letters such as é count as more than one.",
            ),
        ),
        // "é" takes 2 bytes, so 122 of them are 244 bytes.
        (
            "é".repeat(122),
            Some(
                "These lines are too long after the filter: 1. A line fits 242 characters, and letters such as é count as more than one.",
            ),
        ),
        ("a".repeat(242), None),
    ];
    for (text, refused) in cases {
        let (mut core, now) =
            settled_core_with(settings().with_filtered_words(vec!["badword".into()]));
        let actions = submit(&mut core, &["Welcome!"], &text, now);
        match refused {
            Some(text) => assert_eq!(refusal(&actions), text),
            None => assert!(
                actions.contains(&Action::SendInGame("g motd list".into())),
                "{actions:?}"
            ),
        }
    }
}
