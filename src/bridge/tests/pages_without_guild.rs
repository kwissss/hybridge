use super::panel::{member_press, panel_of, panel_press, text};
use super::*;

const OUTSIDE_GUILD: &str = "You must be in a guild to use this command!";

fn admin_opens(core: &mut Core, page: &str, now: Instant) -> Panel {
    panel_of(&core.handle(
        member_press(&format!("open:{page}"), &[], &[ADMIN_ROLE], false, "t1"),
        now,
    ))
    .clone()
}

// The text of each section that opens a page, and whether its button is disabled.
fn sections(panel: &Panel) -> Vec<(String, bool)> {
    panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Section { text, button } if button.id.contains(":area:") => {
                Some((text.clone(), button.disabled))
            }
            _ => None,
        })
        .collect()
}

fn section<'a>(sections: &'a [(String, bool)], title: &str) -> &'a (String, bool) {
    sections
        .iter()
        .find(|(text, _)| text.contains(title))
        .unwrap_or_else(|| panic!("no {title}: {sections:?}"))
}

#[test]
fn outside_a_guild_and_without_a_list_the_guild_pages_do_not_open() {
    let (mut core, now) = ready_core();
    core.handle(line(OUTSIDE_GUILD), now);
    let topic = sections(&admin_opens(&mut core, "members_topic", now));
    for title in ["Member list", "Purge", "Automatic ranks"] {
        let (text, disabled) = section(&topic, title);
        assert!(*disabled, "{title}");
        assert!(
            text.ends_with("\n-# Needs the bridge account in a guild"),
            "{text}"
        );
    }
    for title in ["Joining", "Bans", "Role sync"] {
        assert!(!section(&topic, title).1, "{title}");
    }
    let roles = sections(&admin_opens(&mut core, "roles", now));
    let (text, disabled) = section(&roles, "Rank roles");
    assert!(*disabled);
    assert!(
        text.ends_with("\n-# Needs the bridge account in a guild"),
        "{text}"
    );
    assert!(!section(&roles, "Nicknames").1);
}

#[test]
fn the_reason_names_what_the_bridge_lacks_to_read_the_list() {
    let mut core = core_from(settings());
    let now = Instant::now();
    let reason = |core: &mut Core| {
        let topic = sections(&admin_opens(core, "members_topic", now));
        section(&topic, "Member list")
            .0
            .lines()
            .last()
            .unwrap()
            .to_string()
    };
    assert_eq!(reason(&mut core), "-# Needs the bridge account logged in");
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    assert_eq!(
        reason(&mut core),
        "-# Needs the bridge account connected to Hypixel"
    );
}

#[test]
fn while_the_bridge_can_read_the_list_the_pages_open() {
    let (mut core, now) = ready_core();
    let topic = sections(&admin_opens(&mut core, "members_topic", now));
    for title in ["Member list", "Purge", "Automatic ranks"] {
        let (text, disabled) = section(&topic, title);
        assert!(!disabled, "{title}");
        assert!(!text.contains("Needs"), "{text}");
    }
}

#[test]
fn a_disconnected_bridge_keeps_the_pages_open_with_the_last_list() {
    let (mut core, now) = ready_core();
    feed_online_list(&mut core, now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let topic = sections(&admin_opens(&mut core, "members_topic", now));
    assert!(!section(&topic, "Member list").1);
    let page = text(&admin_opens(&mut core, "members", now));
    assert!(page.contains("TIDEWATERRRRRRRR"), "{page}");
}

fn refused(id: u64, token: &str, text: &str) -> Vec<Action> {
    vec![Action::Respond {
        interaction: Interaction {
            id: NonZeroU64::new(id).unwrap(),
            token: token.into(),
        },
        response: Response::PrivateCard(titled("Settings", text, RED, &[])),
    }]
}

// /config with the page's name and the Open button of an older panel refuse as the greyed
// button does.
#[test]
fn a_page_reached_another_way_refuses_with_the_reason() {
    let (mut core, now) = ready_core();
    core.handle(line(OUTSIDE_GUILD), now);
    let why = "Needs the bridge account in a guild.";
    for page in ["members", "purge", "auto_ranks", "rank_roles"] {
        let opened = core.handle(
            member_press(&format!("open:{page}"), &[], &[ADMIN_ROLE], false, "t1"),
            now,
        );
        assert_eq!(opened, refused(super::panel::PANEL, "t1", why), "{page}");
    }
    core.handle(
        member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let pressed = core.handle(panel_press("area:auto_ranks", &[], "b1"), now);
    assert_eq!(pressed, refused(super::panel::PANEL + 1, "b1", why));
}
