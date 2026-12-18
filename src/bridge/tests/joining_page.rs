use super::auto_links::link;
use super::join_requests::REQUEST;
use super::panel::{PANEL, click, input, panel_of, text};
use super::*;

pub(super) fn private_text(actions: &[Action]) -> &str {
    match actions {
        [
            Action::Respond {
                response:
                    Response::Embed {
                        embed,
                        ephemeral: true,
                    },
                ..
            },
        ] => &embed.description,
        other => panic!("no private reply: {other:?}"),
    }
}

pub(super) fn audit_texts(actions: &[Action]) -> Vec<&str> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Audit { embed, .. } => Some(embed.description.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_admin_turns_auto_accept_on_from_the_joining_page() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(8, "Steve")],
        player_names: super::auto_links::directory_knows(&["Steve"]),
        ..Kept::default()
    });
    let opened = core.handle(input("open:joining", &[], &[ADMIN_ROLE], false, "t1"), now);
    let shown = text(panel_of(&opened));
    assert!(shown.contains("**Auto-accept**"), "{shown}");
    assert!(
        shown.contains("**Minimum SkyBlock level · none**"),
        "{shown}"
    );
    let actions = core.handle(click("toggle:joining.auto_accept", &[], "b1"), now);
    assert_eq!(
        audit_texts(&actions),
        ["<@7> changed the auto-accept from off to on."]
    );
    assert_eq!(
        core.handle(line(REQUEST), now),
        [Action::SendInGame("g accept Steve".into())]
    );
}

#[test]
fn the_minimum_level_comes_from_a_form() {
    let (mut core, now) = ready_core();
    core.handle(input("open:joining", &[], &[ADMIN_ROLE], false, "t1"), now);
    let form = core.handle(click("form:joining.min_level", &[], "b1"), now);
    assert_eq!(
        form,
        [Action::PanelRespond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b1".into(),
            },
            response: PanelResponse::Form {
                id: format!("cfg:{PANEL}:text:joining.min_level"),
                title: "Minimum SkyBlock level".into(),
                fields: vec![FormField {
                    label: "Level for auto-accept, 0 for none".into(),
                    value: "0".into(),
                    long: false,
                    max_length: 3,
                    required: true,
                }],
            },
        }]
    );
    let refused = core.handle(click("text:joining.min_level", &["lots"], "b2"), now);
    assert_eq!(
        private_text(&refused),
        "Write the level as a whole number, such as 100."
    );
    let actions = core.handle(click("text:joining.min_level", &[" 100 "], "b3"), now);
    assert_eq!(
        audit_texts(&actions),
        ["<@7> changed the minimum SkyBlock level from none to 100."]
    );
}

#[test]
fn officers_open_the_joining_page_but_cannot_change_its_settings() {
    let (mut core, now) = ready_core();
    let opened = core.handle(
        input("open:joining", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    );
    let shown = text(panel_of(&opened));
    assert!(shown.contains("## 🚪 Joining"), "{shown}");
    assert!(!shown.contains("Auto-accept"), "{shown}");
    let control = format!("cfg:{PANEL}:toggle:joining.auto_accept");
    let refused = core.handle(input(&control, &[], &[OFFICER_ROLE], false, "b1"), now);
    assert_eq!(private_text(&refused), "Only admins can change settings.");
}
