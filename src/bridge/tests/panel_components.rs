use super::panel::{PANEL, input};
use super::*;
use crate::bridge::components::{COMPONENTS, component_count};
use crate::bridge::panel_pages::AREAS;

// The bot has an avatar, which the overview shows in a thumbnail.
fn with_avatar(core: &mut Core, now: Instant) {
    core.handle(
        Event::BotAccess(BotAccess {
            avatar: Some("https://cdn.discordapp.com/avatars/1/a.png".into()),
            ..BotAccess::default()
        }),
        now,
    );
}

// Each page that the member opens with /config, and a page's own views behind a control, with
// the components of each that are over Discord's limit.
fn over_the_limit(core: &mut Core, now: Instant, roles: &[u64], manager: bool) -> Vec<String> {
    let mut seen = Vec::new();
    let mut over = Vec::new();
    let mut count = |name: String, actions: Vec<Action>| {
        if let Some(Action::PanelRespond {
            response: PanelResponse::Open(panel) | PanelResponse::Update(panel),
            ..
        }) = actions.first()
        {
            let count = component_count(panel);
            if count > COMPONENTS {
                over.push(format!("{name}: {count}"));
            }
            seen.push(name);
        }
    };
    for area in AREAS {
        let name = area.page().name;
        let actions = core.handle(
            input(&format!("open:{name}"), &[], roles, manager, "t1"),
            now,
        );
        count(name.into(), actions);
    }
    core.handle(input("open:permissions", &[], roles, manager, "t1"), now);
    let picked = core.handle(
        input(
            &format!("cfg:{PANEL}:permissions:role"),
            &[&OFFICER_ROLE.to_string()],
            roles,
            manager,
            "b1",
        ),
        now,
    );
    count("permissions with a role".into(), picked);
    assert!(!seen.is_empty(), "no page opened");
    over
}

#[test]
fn a_fresh_install_draws_every_page_within_discords_component_limit() {
    let mut core = core_from(Settings::default());
    let now = Instant::now();
    with_avatar(&mut core, now);
    assert_eq!(
        over_the_limit(&mut core, now, &[], true),
        Vec::<String>::new()
    );
}
