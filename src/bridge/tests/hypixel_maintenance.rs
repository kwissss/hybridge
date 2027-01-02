use super::hypixel_news::{
    MAINTENANCE, STATUS, STATUS_BEFORE_INCIDENT, card, news_core, posts_and_lines,
};
use super::*;

const COMPLETED: &str = "Completed\nThe scheduled maintenance has been completed.";
const LINK: &str =
    "-# Hypixel status · [View the maintenance](https://status.hypixel.net/incidents/64k317jqkfdc)";

// The capture as it read while the maintenance had only its first updates. Without any, the page
// does not list it yet.
fn maintenance_with(name: &str, updates: usize) -> String {
    let mut page: serde_json::Value = serde_json::from_str(MAINTENANCE).unwrap();
    let list = page["scheduled_maintenances"].as_array_mut().unwrap();
    if updates == 0 {
        list.retain(|maintenance| maintenance["name"] != name);
    }
    for maintenance in list {
        if maintenance["name"] == name {
            let all = maintenance["incident_updates"].as_array_mut().unwrap();
            all.drain(..all.len() - updates);
        }
    }
    page.to_string()
}

fn read_maintenance(core: &mut Core, page: &str, now: Instant) -> Vec<Action> {
    let actions = core.handle(fetched(Fetch::HypixelMaintenance, page), now);
    posts_and_lines(core, actions, now)
}

fn skyblock_maintenance(color: u32, update: &str) -> Action {
    card(
        color,
        &format!(
            "**SkyBlock Maintenance** · {update}\n**Starts** · <t:1796734800:f>, <t:1796734800:R>\n**Ends** · <t:1796756400:f>\n{LINK}"
        ),
    )
}

// The posts of the latest update in the capture.
fn completed() -> Vec<Action> {
    vec![
        skyblock_maintenance(GREEN, COMPLETED),
        gc("Hypixel status | SkyBlock Maintenance - The scheduled maintenance has been completed."),
    ]
}

#[test]
fn a_new_maintenance_and_each_new_update_post_once_with_the_planned_times_on_the_card() {
    let (mut core, now) = news_core(Kept::default());
    let page = maintenance_with("SkyBlock Maintenance", 0);
    assert_eq!(read_maintenance(&mut core, &page, now), vec![]);

    for (updates, color, update, line) in [
        (
            1,
            YELLOW,
            "Scheduled\nSkyBlock will be undergoing maintenance to deploy the 0.28 update. During this time, SkyBlock will be unavailable. We are estimating this maintenance to take up to 6 hours, assuming no unforeseen issues occur.",
            "SkyBlock will be undergoing maintenance to deploy the 0.28 update. During this time, SkyBlock will be unavailable. We are estimating this maintenance to take up to 6 hours, assuming no unforeseen issues occur.",
        ),
        (
            2,
            YELLOW,
            "Scheduled\nMaintenance will begin as scheduled in 60 minutes.",
            "Maintenance will begin as scheduled in 60 minutes.",
        ),
        (
            3,
            RED,
            "In progress\nScheduled maintenance is currently in progress. We will provide updates as necessary.",
            "Scheduled maintenance is currently in progress. We will provide updates as necessary.",
        ),
        (
            4,
            GREEN,
            "Completed\nThe scheduled maintenance has been completed.",
            "The scheduled maintenance has been completed.",
        ),
    ] {
        let now = now + Duration::from_secs(10 * updates as u64);
        let page = maintenance_with("SkyBlock Maintenance", updates);
        assert_eq!(
            read_maintenance(&mut core, &page, now),
            vec![
                skyblock_maintenance(color, update),
                gc(&format!("Hypixel status | SkyBlock Maintenance - {line}")),
            ],
            "{updates}"
        );
        assert_eq!(read_maintenance(&mut core, &page, now), vec![], "{updates}");
    }
}

#[test]
fn the_first_read_after_a_start_posts_no_old_maintenance() {
    let (mut core, now) = news_core(Kept::default());
    let page = maintenance_with("SkyBlock Maintenance", 3);
    assert_eq!(read_maintenance(&mut core, &page, now), vec![]);
    // The next read posts only the update that came since.
    assert_eq!(read_maintenance(&mut core, MAINTENANCE, now), completed());
}

fn cards(actions: &[Action]) -> usize {
    (actions.iter())
        .filter(|action| matches!(action, Action::PostCard { .. }))
        .count()
}

// The maintenance of the capture under another name and with other components.
fn renamed(name: &str, components: &[&str]) -> String {
    let mut page: serde_json::Value = serde_json::from_str(MAINTENANCE).unwrap();
    let maintenance = &mut page["scheduled_maintenances"][0];
    maintenance["name"] = name.into();
    maintenance["components"] = components
        .iter()
        .map(|component| serde_json::json!({ "name": component }))
        .collect();
    page.to_string()
}

#[test]
fn only_maintenance_that_affects_playing_posts() {
    for (label, components, posts) in [
        ("captured: Forums Maintenance", &["Forums"][..], false),
        ("captured: Wiki Maintenance", &[], false),
        ("captured: Hypixel Store Maintenance", &["Store"], false),
        ("captured: Public API Maintenance", &["Public API"], false),
        (
            "captured: Developer Dashboard Maintenance",
            &["Developer Dashboard"],
            false,
        ),
        (
            "captured: SkyBlock Profiles Maintenance",
            &["SkyBlock", "Public API"],
            true,
        ),
        ("captured: SMP Maintenance", &["Hypixel SMP"], true),
        ("SkyBlock Store Maintenance", &["SkyBlock"], true),
        ("Network Maintenance", &[], true),
        ("Restored Worlds Maintenance", &[], true),
    ] {
        let (mut core, now) = news_core(Kept::default());
        let page = maintenance_with("SkyBlock Maintenance", 0);
        read_maintenance(&mut core, &page, now);
        let name = label.trim_start_matches("captured: ");
        let seen = read_maintenance(&mut core, &renamed(name, components), now);
        // The capture has four updates.
        assert_eq!(cards(&seen), if posts { 4 } else { 0 }, "{label}: {seen:?}");
        assert_eq!(seen.is_empty(), !posts, "{label}: {seen:?}");
    }
}

#[test]
fn a_failed_read_of_one_list_does_not_affect_the_other() {
    let failed = |fetch: Fetch| fetched_with_limit(fetch, 503, "<html>", None);
    let (mut core, now) = news_core(Kept::default());
    core.handle(fetched(Fetch::HypixelStatus, STATUS_BEFORE_INCIDENT), now);
    let page = maintenance_with("SkyBlock Maintenance", 3);
    core.handle(fetched(Fetch::HypixelMaintenance, &page), now);

    // The incidents fail, and the maintenance has one new update.
    let now = now + Duration::from_secs(300);
    core.handle(failed(Fetch::HypixelStatus), now);
    assert_eq!(read_maintenance(&mut core, MAINTENANCE, now), completed());

    // The maintenance fails, and the incidents have one new incident with three updates.
    let now = now + Duration::from_secs(300);
    core.handle(failed(Fetch::HypixelMaintenance), now);
    let actions = core.handle(fetched(Fetch::HypixelStatus, STATUS), now);
    assert_eq!(cards(&actions), 3, "{actions:?}");

    // Both answer again with nothing new.
    let now = now + Duration::from_secs(300);
    let actions = core.handle(fetched(Fetch::HypixelStatus, STATUS), now);
    assert_eq!(posts_and_lines(&mut core, actions, now), vec![]);
    assert_eq!(read_maintenance(&mut core, MAINTENANCE, now), vec![]);
}

#[test]
fn an_update_from_while_the_status_news_was_off_does_not_post() {
    for (turned_off, expected) in [(false, completed()), (true, vec![])] {
        let (mut core, now) = news_core(Kept::default());
        let page = maintenance_with("SkyBlock Maintenance", 3);
        read_maintenance(&mut core, &page, now);
        if turned_off {
            core.handle(
                super::panel::member_press("open:news", &[], &[ADMIN_ROLE], false, "t1"),
                now,
            );
            for interaction in ["b1", "b2"] {
                let press =
                    super::panel::panel_press("toggle:hypixel_news.status", &[], interaction);
                core.handle(press, now);
                core.handle(Event::Tick, now);
            }
        }
        assert_eq!(read_maintenance(&mut core, MAINTENANCE, now), expected);
    }
}

#[test]
fn the_card_leaves_out_planned_times_that_the_bridge_cannot_read() {
    for (start, planned) in [
        (
            "captured: 2026-10-06T08:00:00.000-04:00",
            Some(1_791_288_000),
        ),
        ("2026-12-08T13:00:00Z", Some(1_796_734_800)),
        ("2026-12-08T18:30:00+05:30", Some(1_796_734_800)),
        ("2026-12-31T23:30:00-05:00", Some(1_798_777_800)),
        ("2026-12-08", None),
        ("2026-13-08T08:00:00Z", None),
        ("2026-12-08T25:00:00Z", None),
        ("2026-12-08T08:00:00", None),
        ("99999999999-12-08T08:00:00Z", None),
        ("soon", None),
    ] {
        let (mut core, now) = news_core(Kept::default());
        let page = maintenance_with("SkyBlock Maintenance", 3);
        read_maintenance(&mut core, &page, now);
        let time = start.trim_start_matches("captured: ");
        let page = MAINTENANCE.replace("2026-12-08T08:00:00.000-05:00", time);
        let line = planned.map_or(String::new(), |start| {
            format!("\n**Starts** · <t:{start}:f>, <t:{start}:R>\n**Ends** · <t:1796756400:f>")
        });
        let expected = card(
            GREEN,
            &format!("**SkyBlock Maintenance** · {COMPLETED}{line}\n{LINK}"),
        );
        let seen = read_maintenance(&mut core, &page, now);
        assert_eq!(seen[0], expected, "{start}");
    }
}
