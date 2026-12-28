use super::panel::{member_press, panel_of, text, values};
use super::*;

const OTHER_PANEL: u64 = 910;

// An admin's press on a second panel, which another admin opened.
pub(super) fn other(control: &str, token: &str) -> Event {
    other_with(control, &[], token)
}

pub(super) fn other_with(control: &str, values: &[&str], token: &str) -> Event {
    match member_press(control, values, &[ADMIN_ROLE], false, token) {
        Event::SlashCommand(mut command) => {
            command.interaction.id = NonZeroU64::new(OTHER_PANEL).unwrap();
            Event::SlashCommand(command)
        }
        Event::Press(mut press) => {
            press.interaction.id = NonZeroU64::new(OTHER_PANEL).unwrap();
            press.control = format!("cfg:{OTHER_PANEL}:{control}");
            Event::Press(press)
        }
        _ => unreachable!(),
    }
}

fn edits(actions: &[Action]) -> Vec<(&str, &Panel)> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::EditPanel {
                interaction: Interaction { token, .. },
                panel,
            } => Some((token.as_str(), panel)),
            _ => None,
        })
        .collect()
}

// Two admins look at the Chat look page, each on a panel of their own.
fn two_panels_on_chat_look() -> (Core, Instant) {
    let (mut core, now) = ready_core();
    core.handle(
        member_press("open:chat_look", &[], &[ADMIN_ROLE], false, "a1"),
        now,
    );
    core.handle(other("open:chat_look", "b1"), now);
    (core, now)
}

#[test]
fn a_change_on_one_panel_shows_on_the_other_open_panel_as_one_edit() {
    let (mut core, now) = two_panels_on_chat_look();
    let actions = core.handle(other("toggle:relay.chat_time", "b2"), now);
    assert!(
        values(panel_of(&actions)).contains(&("↳ Time", "On")),
        "{actions:?}"
    );
    let edits = edits(&actions);
    let [("a1", panel)] = edits.as_slice() else {
        panic!("{edits:?}");
    };
    assert!(
        values(panel).contains(&("↳ Time", "On")),
        "{:?}",
        values(panel)
    );
}

#[test]
fn news_that_a_page_does_not_show_leaves_it_unedited() {
    let (mut core, now) = ready_core();
    // Opening the panel checks the API key, which the Nicknames page does not show.
    core.handle(
        member_press("open:nicknames", &[], &[ADMIN_ROLE], false, "a1"),
        now,
    );
    let checked = core.handle(
        Event::Fetched(Fetched {
            fetch: Fetch::KeyCheck,
            result: Ok(ApiResponse {
                status: 200,
                body: r#"{"success":true}"#.into(),
                rate_limit: None,
                retry_after: None,
            }),
        }),
        now,
    );
    assert_eq!(edits(&checked), []);
    assert_eq!(
        edits(&core.handle(Event::Tick, now + Duration::from_secs(5))),
        []
    );
}

#[test]
fn an_open_panel_gets_at_most_one_edit_in_2_seconds() {
    let (mut core, now) = two_panels_on_chat_look();
    let first = core.handle(other("toggle:relay.chat_time", "b2"), now);
    assert_eq!(edits(&first).len(), 1, "{first:?}");
    let soon = now + Duration::from_secs(1);
    let second = core.handle(other("toggle:relay.chat_time", "b3"), soon);
    assert!(values(panel_of(&second)).contains(&("↳ Time", "Off")));
    assert_eq!(edits(&second), []);
    assert_eq!(
        edits(&core.handle(Event::Tick, now + Duration::from_millis(1900))),
        []
    );
    let due = core.handle(Event::Tick, now + Duration::from_secs(2));
    let edits = edits(&due);
    let [("a1", panel)] = edits.as_slice() else {
        panic!("{edits:?}");
    };
    assert!(
        values(panel).contains(&("↳ Time", "Off")),
        "{:?}",
        values(panel)
    );
}

#[test]
fn the_rank_roles_page_reads_the_ranks_and_shows_them_when_they_arrive() {
    let (mut core, now) = ready_core();
    let page = core.handle(
        member_press("open:rank_roles", &[], &[ADMIN_ROLE], false, "b1"),
        now,
    );
    assert!(text(panel_of(&page)).contains("Reading the guild's ranks from its member list…"));
    let list = [
        "-----------------------------------------------------",
        "Guild Name: Quiet Harbor Lanterns",
        "",
        "                             -- Guild Master --",
        "[VIP+] TIDEWATERRRRRRRR ●  ",
        "",
        "                             -- Officer --",
        "[VIP] Steve ●  ",
        "Total Members: 2",
        "Online Members: 1",
        "-----------------------------------------------------",
    ];
    let later = now + Duration::from_secs(6);
    let edits: Vec<Action> = list
        .iter()
        .flat_map(|line_text| core.handle(line(line_text), later))
        .filter(|action| matches!(action, Action::EditPanel { .. }))
        .collect();
    let [
        Action::EditPanel {
            interaction: Interaction { token, .. },
            panel,
        },
    ] = edits.as_slice()
    else {
        panic!("{edits:?}");
    };
    assert_eq!(token, "b1");
    let ranks: Vec<&str> = panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Select(Select::Roles { placeholder, .. })
                if placeholder.starts_with("Role for") =>
            {
                Some(placeholder.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(ranks, ["Role for Guild Master", "Role for Officer"]);
}
