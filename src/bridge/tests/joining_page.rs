use super::auto_links::{id, link};
use super::feature_permissions::channels;
use super::join_requests::REQUEST;
use super::panel::{PANEL, click, input, labels, panel_of, text, values};
use super::waitlist::SIGN_UP_CHANNEL;
use super::*;

pub(super) fn private_text(actions: &[Action]) -> String {
    match actions {
        [
            Action::Respond {
                response: Response::PrivateCard(embed),
                ..
            },
        ] => card_text(embed),
        other => panic!("no private reply: {other:?}"),
    }
}

#[test]
fn an_admin_turns_auto_accept_on_from_the_joining_page() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(8, "Steve")],
        player_names: super::auto_links::directory_knows(&["Steve"]),
        ..Kept::default()
    });
    let opened = core.handle(input("open:joining", &[], &[ADMIN_ROLE], false, "t1"), now);
    assert_eq!(
        values(panel_of(&opened))[..3],
        [
            ("Auto-accept", "Off"),
            ("Minimum level", "None"),
            ("Welcome", "Off")
        ]
    );
    let actions = core.handle(click("toggle:joining.auto_accept", &[], "b1"), now);
    assert_eq!(
        super::setting_entries::audits(&actions),
        ["Auto-accept · Members › Joining\n**Before:** off\n**After:** on"]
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
        super::setting_entries::audits(&actions),
        ["Minimum SkyBlock level · Members › Joining\n**Before:** none\n**After:** 100"]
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
    assert!(shown.contains("## Joining"), "{shown}");
    assert_eq!(labels(panel_of(&opened)), ["Back"]);
    let control = format!("cfg:{PANEL}:toggle:joining.auto_accept");
    let refused = core.handle(input(&control, &[], &[OFFICER_ROLE], false, "b1"), now);
    assert_eq!(private_text(&refused), "Only admins can change settings.");
}

#[test]
fn the_welcome_message_shows_only_while_welcome_is_on() {
    let (mut core, now) = ready_core();
    let opened = core.handle(input("open:joining", &[], &[ADMIN_ROLE], false, "t1"), now);
    let shown = text(panel_of(&opened));
    assert!(!shown.contains("Welcome message"), "{shown}");
    let on = core.handle(click("toggle:joining.welcome", &[], "b1"), now);
    assert!(
        values(panel_of(&on)).contains(&("Welcome message", "Change message")),
        "{on:?}"
    );
}

#[test]
fn the_waitlist_section_shows_only_while_the_waitlist_works() {
    let opened = |core: &mut Core, now: Instant| {
        let opened = core.handle(input("open:joining", &[], &[ADMIN_ROLE], false, "t1"), now);
        text(panel_of(&opened))
    };
    let (mut core, now) = ready_core();
    let unset = opened(&mut core, now);
    assert!(!unset.contains("### Waitlist"), "{unset}");
    let (mut core, now) =
        ready_core_with(settings().with_waitlist_channel(Some(id(SIGN_UP_CHANNEL))));
    let working = opened(&mut core, now);
    assert!(
        working.contains("### Waitlist\nNobody is waiting."),
        "{working}"
    );
    core.handle(channels(&[(SIGN_UP_CHANNEL, false)]), now);
    let refused = opened(&mut core, now);
    assert!(!refused.contains("### Waitlist"), "{refused}");
}

#[test]
fn a_waitlist_channel_without_access_warns_under_its_menu_once() {
    let (mut core, now) =
        ready_core_with(settings().with_waitlist_channel(Some(id(SIGN_UP_CHANNEL))));
    core.handle(channels(&[(SIGN_UP_CHANNEL, false)]), now);
    let opened = core.handle(input("open:joining", &[], &[ADMIN_ROLE], false, "t1"), now);
    let blocks = &panel_of(&opened).blocks;
    let notice = "Waitlist is off until the bot can view and post in <#50>.";
    let menu = blocks
        .iter()
        .position(|block| matches!(block, Block::Select(Select::Channel { selected, .. }) if *selected == Some(id(SIGN_UP_CHANNEL))))
        .expect("the waitlist menu");
    assert_eq!(
        blocks[menu - 1..=menu + 1]
            .iter()
            .filter_map(|block| match block {
                Block::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>(),
        [
            "**⚠️ Waitlist**\nThe sign-up message goes in this channel.",
            notice
        ]
    );
    let shown = text(panel_of(&opened));
    assert_eq!(shown.matches(notice).count(), 1, "{shown}");
    let officer = core.handle(
        input("open:joining", &[], &[OFFICER_ROLE], false, "t2"),
        now,
    );
    let shown = text(panel_of(&officer));
    assert_eq!(shown.matches(notice).count(), 1, "{shown}");
    core.handle(channels(&[(SIGN_UP_CHANNEL, true)]), now);
    let granted = core.handle(input("open:joining", &[], &[ADMIN_ROLE], false, "t3"), now);
    let shown = text(panel_of(&granted));
    assert!(
        shown.contains("**Waitlist**\nThe sign-up message goes in this channel.")
            && !shown.contains(notice),
        "{shown}"
    );
}
