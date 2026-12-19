use super::member_card::{facts, page_open, selects};
use super::members_page::{
    BRIDGE_ACCOUNT, edited, feed, four_members, list_of, listed, officer_clicks, officer_opens,
};
use super::panel::{PANEL, input, labels, panel_of, text};
use super::*;
use crate::bridge::components::{COMPONENTS, component_count};

fn finds(core: &mut Core, name: &str, now: Instant) -> Vec<Action> {
    core.handle(
        input(
            &format!("cfg:{PANEL}:members:found"),
            &[name],
            &[OFFICER_ROLE],
            false,
            "s1",
        ),
        now,
    )
}

// The results under the member list: their line, and the menu of the matching members.
fn results(panel: &Panel) -> (String, Vec<(String, String)>) {
    let line = match panel.blocks.iter().rev().find_map(|block| match block {
        Block::Text(text) => Some(text.clone()),
        _ => None,
    }) {
        Some(line) => line,
        None => panic!("{panel:?}"),
    };
    let options = selects(panel)
        .into_iter()
        .filter_map(|select| match select {
            Select::Choice {
                id,
                placeholder,
                options,
                ..
            } if placeholder == "Pick a member who matches" => {
                assert_eq!(*id, format!("cfg:{PANEL}:members:match"));
                Some(options.clone())
            }
            _ => None,
        })
        .next()
        .unwrap_or_default();
    (line, options)
}

#[test]
fn find_a_member_asks_for_a_name() {
    let (mut core, later) = page_open();
    let page = officer_clicks(&mut core, "members:page:0", later);
    assert_eq!(labels(panel_of(&page)), ["Find a member", "Back"]);
    assert_eq!(
        officer_clicks(&mut core, "members:find", later),
        [Action::PanelRespond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b1".into(),
            },
            response: PanelResponse::Form {
                id: format!("cfg:{PANEL}:members:found"),
                title: "Find a member".into(),
                fields: vec![FormField {
                    label: "Name or part of a name".into(),
                    value: String::new(),
                    long: false,
                    max_length: 16,
                    required: true,
                }],
            },
        }]
    );
}

#[test]
fn a_name_that_one_member_has_opens_their_card() {
    let (mut core, later) = page_open();
    assert_eq!(
        facts(&finds(&mut core, "tEV", later)),
        "## Steve\nRank **Officer**\n🟢 Online now\nLinked to <@7>"
    );
}

#[test]
fn a_name_that_several_members_have_shows_a_menu_of_them() {
    let (mut core, later) = page_open();
    let found = finds(&mut core, "a", later);
    assert_eq!(
        results(panel_of(&found)),
        (
            "2 members match \"a\".".into(),
            vec![
                ("KRISTIAAAAAAAAAN".into(), BRIDGE_ACCOUNT.to_string()),
                ("Alex".into(), ALEX.to_string()),
            ]
        )
    );
    // The results stay while the page redraws.
    let page = officer_clicks(&mut core, "members:page:0", later);
    assert_eq!(results(panel_of(&page)).0, "2 members match \"a\".");
    let picked = core.handle(
        input(
            &format!("cfg:{PANEL}:members:match"),
            &[ALEX.as_str()],
            &[OFFICER_ROLE],
            false,
            "s1",
        ),
        later,
    );
    assert_eq!(
        facts(&picked),
        "## Alex\nRank **Member**\n⚫ Seen <t:1690000000:R>\nNot linked"
    );
    // Back leads to the list with the results that the viewer left.
    let back = officer_clicks(&mut core, "members:back", later);
    assert_eq!(results(panel_of(&back)).0, "2 members match \"a\".");
}

// The results follow the member list, so a member who leaves drops out of them.
#[test]
fn one_match_left_reads_in_the_singular() {
    let (mut core, later) = page_open();
    finds(&mut core, "a", later);
    core.handle(line("[MVP+] Alex left the guild!"), later);
    let page = officer_clicks(&mut core, "members:page:0", later);
    assert_eq!(results(panel_of(&page)).0, "1 member matches \"a\".");
}

#[test]
fn a_name_that_no_member_has_says_so() {
    let (mut core, later) = page_open();
    let found = finds(&mut core, "Herobrine", later);
    let shown = text(panel_of(&found));
    assert!(
        shown.ends_with("No member matches \"Herobrine\"."),
        "{shown}"
    );
    assert_eq!(results(panel_of(&found)).1, Vec::new());
}

#[test]
fn more_matches_than_a_menu_holds_say_how_many_more() {
    let (mut core, now) = ready_core();
    // An admin's page also shows its setting, so it is the largest form of the page.
    let opened = core.handle(input("open:members", &[], &[ADMIN_ROLE], false, "t1"), now);
    sends_over_time(&mut core, opened, now);
    let mut list = vec![line("                             -- Member --")];
    list.extend((1..=30).map(|n| listed(&format!("[VIP] Player_{n:02} ●  "), &[false])));
    let later = now + Duration::from_secs(6);
    feed(&mut core, list_of(list), later);
    let found = core.handle(
        input(
            &format!("cfg:{PANEL}:members:found"),
            &["player"],
            &[ADMIN_ROLE],
            false,
            "s1",
        ),
        later,
    );
    let panel = panel_of(&found);
    assert!(
        text(panel).contains("Longest inactivity notice"),
        "{panel:?}"
    );
    assert!(component_count(panel) <= COMPONENTS, "{panel:?}");
    let (line, options) = results(panel);
    assert_eq!(
        line,
        "30 members match \"player\". The menu shows the first 25. \
         Type more of the name to find the other 5."
    );
    let expected: Vec<(String, String)> = (1..=25)
        .map(|n| (format!("Player_{n:02}"), format!("Player_{n:02}")))
        .collect();
    assert_eq!(options, expected);
}

#[test]
fn opening_the_page_again_drops_the_results() {
    let (mut core, later) = page_open();
    all_permissions(&mut core, later);
    let later = guild_info_answered(&mut core, later);
    finds(&mut core, "a", later);
    let opened = officer_opens(&mut core, later);
    sends_over_time(&mut core, opened, later);
    let shown = edited(&feed(
        &mut core,
        four_members(),
        later + Duration::from_secs(6),
    ));
    assert!(shown.ends_with("⚫ Bob"), "{shown}");
}
