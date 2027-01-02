use super::*;

// captured: Hypixel's status page with its two latest incidents, both resolved.
pub(super) const STATUS: &str = include_str!("fixtures/hypixel_status.json");
// The capture as it read before the latest incident.
pub(super) const STATUS_BEFORE_INCIDENT: &str =
    include_str!("fixtures/hypixel_status_before_incident.json");
// The capture as it read while the latest incident had only its first update.
const STATUS_INVESTIGATING: &str = include_str!("fixtures/hypixel_status_investigating.json");
// captured: the SkyBlock skills resource, which carries the SkyBlock version, without the skills.
const SKYBLOCK_VERSION: &str = include_str!("fixtures/hypixel_skyblock_version.json");

// captured: the scheduled maintenance of Hypixel's status page, cut to its latest maintenance of
// SkyBlock, the forums, and the wiki.
pub(super) const MAINTENANCE: &str = include_str!("fixtures/hypixel_maintenance.json");

const READ_INTERVAL: Duration = Duration::from_secs(300);

pub(super) fn news_core(kept: Kept) -> (Core, Instant) {
    settled_core_with((
        settings()
            .with_hypixel_status(true)
            .with_skyblock_updates(true),
        kept,
    ))
}

pub(super) fn card(color: u32, section: &str) -> Action {
    Action::PostCard {
        channel: GUILD_CHANNEL,
        card: Card {
            footnote: None,
            spaced: false,
            undivided_buttons: false,
            color: Some(color),
            head: None,
            waits: None,
            sections: vec![section.into()],
            buttons: Vec::new(),
        },
    }
}

pub(super) fn posts_and_lines(core: &mut Core, actions: Vec<Action>, now: Instant) -> Vec<Action> {
    let (mut seen, rest): (Vec<Action>, _) = actions
        .into_iter()
        .partition(|action| matches!(action, Action::PostCard { .. }));
    seen.extend(sends_over_time(core, rest, now));
    seen
}

pub(super) fn fetches(actions: &[Action]) -> Vec<&Fetch> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Fetch(fetch) => Some(fetch),
            _ => None,
        })
        .collect()
}

#[test]
fn the_bridge_reads_each_source_at_the_start_and_every_5_minutes() {
    let mut core = core_from((
        settings()
            .with_hypixel_status(true)
            .with_skyblock_updates(true)
            .with_patch_notes(true),
        Kept::default(),
    ));
    let start = Instant::now();
    let actions = core.handle(Event::Tick, start);
    assert_eq!(
        fetches(&actions),
        [
            &Fetch::HypixelStatus,
            &Fetch::HypixelMaintenance,
            &Fetch::SkyBlockVersion,
            &Fetch::PatchNotes
        ]
    );
    core.handle(fetched(Fetch::HypixelStatus, STATUS), start);
    core.handle(fetched(Fetch::HypixelMaintenance, MAINTENANCE), start);
    core.handle(fetched(Fetch::SkyBlockVersion, SKYBLOCK_VERSION), start);
    core.handle(fetched(Fetch::PatchNotes, ""), start);
    let early = core.handle(Event::Tick, start + READ_INTERVAL - Duration::from_secs(1));
    assert!(fetches(&early).is_empty(), "{early:?}");
    let due = core.handle(Event::Tick, start + READ_INTERVAL);
    assert_eq!(
        fetches(&due),
        [
            &Fetch::HypixelStatus,
            &Fetch::HypixelMaintenance,
            &Fetch::SkyBlockVersion,
            &Fetch::PatchNotes
        ]
    );
}

#[test]
fn each_kind_of_news_has_a_setting_that_stops_its_reads() {
    for (status, version, patch_notes, expected) in [
        (
            true,
            false,
            false,
            vec![&Fetch::HypixelStatus, &Fetch::HypixelMaintenance],
        ),
        (false, true, false, vec![&Fetch::SkyBlockVersion]),
        (false, false, true, vec![&Fetch::PatchNotes]),
        (false, false, false, vec![]),
    ] {
        let mut core = core_from(
            settings()
                .with_hypixel_status(status)
                .with_skyblock_updates(version)
                .with_patch_notes(patch_notes),
        );
        let actions = core.handle(Event::Tick, Instant::now());
        assert_eq!(
            fetches(&actions),
            expected,
            "{status} {version} {patch_notes}"
        );
    }
}

#[test]
fn all_kinds_of_news_are_on_by_default() {
    let mut core = core_from(Settings::default());
    let actions = core.handle(Event::Tick, Instant::now());
    assert_eq!(
        fetches(&actions),
        [
            &Fetch::HypixelStatus,
            &Fetch::HypixelMaintenance,
            &Fetch::SkyBlockVersion,
            &Fetch::PatchNotes
        ]
    );
}

#[test]
fn the_first_read_after_a_start_posts_no_old_incident() {
    let (mut core, now) = news_core(Kept::default());
    let actions = core.handle(fetched(Fetch::HypixelStatus, STATUS), now);
    assert_eq!(posts_and_lines(&mut core, actions, now), vec![]);
}

#[test]
fn a_new_incident_and_each_new_update_post_once_in_guild_chat_and_on_discord() {
    let (mut core, now) = news_core(Kept::default());
    core.handle(fetched(Fetch::HypixelStatus, STATUS_BEFORE_INCIDENT), now);

    let now = now + READ_INTERVAL;
    let actions = core.handle(fetched(Fetch::HypixelStatus, STATUS_INVESTIGATING), now);
    assert_eq!(
        posts_and_lines(&mut core, actions, now),
        vec![
            card(
                RED,
                "**Connectivity Issues** · Investigating\nWe are currently investigating connectivity issues across the network and web services.\n-# Hypixel status · [View the incident](https://status.hypixel.net/incidents/c2jh830qr3s7)"
            ),
            gc(
                "Hypixel status | Connectivity Issues - We are currently investigating connectivity issues across the network and web services."
            ),
        ]
    );

    let now = now + READ_INTERVAL;
    let actions = core.handle(fetched(Fetch::HypixelStatus, STATUS), now);
    assert_eq!(
        posts_and_lines(&mut core, actions, now),
        vec![
            card(
                YELLOW,
                "**Connectivity Issues** · Monitoring\nConnectivity has been restored and we are monitoring\n-# Hypixel status · [View the incident](https://status.hypixel.net/incidents/c2jh830qr3s7)"
            ),
            card(
                GREEN,
                "**Connectivity Issues** · Resolved\nThis incident has been resolved.\n-# Hypixel status · [View the incident](https://status.hypixel.net/incidents/c2jh830qr3s7)"
            ),
            gc(
                "Hypixel status | Connectivity Issues - Connectivity has been restored and we are monitoring"
            ),
            gc("Hypixel status | Connectivity Issues - This incident has been resolved."),
        ]
    );

    let now = now + READ_INTERVAL;
    let actions = core.handle(fetched(Fetch::HypixelStatus, STATUS), now);
    assert_eq!(posts_and_lines(&mut core, actions, now), vec![]);
}

// The ID and the status of the incident hold what the core writes for Steve's head.
#[test]
fn an_incident_makes_no_head_place() {
    let place = super::super::head_places::head_place(Some(STEVE));
    let (mut core, now) = news_core(Kept::default());
    let later = now + READ_INTERVAL;
    core.handle(super::head_emojis::listed(&[(STEVE.as_str(), 77)]), now);
    core.handle(fetched(Fetch::HypixelStatus, STATUS_BEFORE_INCIDENT), now);
    let status = STATUS_INVESTIGATING
        .replace("c2jh830qr3s7", &place)
        .replace("\"investigating\"", &format!("\"{place}\""));
    let actions = format!(
        "{:?}",
        core.handle(fetched(Fetch::HypixelStatus, &status), later)
    );
    assert!(actions.contains("View the incident"), "{actions}");
    assert!(!actions.contains(&format!("<:{STEVE}")), "{actions}");
}

#[test]
fn a_title_a_text_and_a_version_with_markdown_show_as_they_are() {
    let (mut core, now) = core_after_update(Duration::from_secs(3600));
    core.handle(fetched(Fetch::HypixelStatus, STATUS_BEFORE_INCIDENT), now);
    let investigating = STATUS_INVESTIGATING
        .replace("Connectivity Issues", "SMP_1 *lag*")
        .replace("We are currently investigating", "# We look **at** <@7>");
    let mut actions = core.handle(fetched(Fetch::HypixelStatus, &investigating), now);
    let version = SKYBLOCK_VERSION.replace("0.28.0.12", "0.29_*beta*");
    actions.extend(core.handle(fetched(Fetch::SkyBlockVersion, &version), now));
    assert_eq!(
        posts_and_lines(&mut core, actions, now)[..2],
        [
            card(
                RED,
                "**SMP\\_1 \\*lag\\*** · Investigating\n\\# We look \\*\\*at\\*\\* \\<\\@7> connectivity issues across the network and web services.\n-# Hypixel status · [View the incident](https://status.hypixel.net/incidents/c2jh830qr3s7)"
            ),
            card(
                GREEN,
                "SkyBlock was updated to **0.29\\_\\*beta\\***. Servers may restart."
            ),
        ]
    );
}

#[test]
fn a_failed_read_posts_nothing_and_keeps_what_the_bridge_knows() {
    let (mut core, now) = news_core(Kept::default());
    core.handle(fetched(Fetch::HypixelStatus, STATUS), now);
    for failed in [
        Event::Fetched(Fetched {
            fetch: Fetch::HypixelStatus,
            result: Err("timed out".into()),
        }),
        fetched_with_limit(Fetch::HypixelStatus, 503, "<html>", None),
    ] {
        let actions = core.handle(failed, now);
        assert_eq!(posts_and_lines(&mut core, actions, now), vec![]);
    }
    let actions = core.handle(fetched(Fetch::HypixelStatus, STATUS), now);
    assert_eq!(posts_and_lines(&mut core, actions, now), vec![]);
}

#[test]
fn a_long_update_is_shortened_to_one_line() {
    let (mut core, now) = news_core(Kept::default());
    core.handle(fetched(Fetch::HypixelStatus, STATUS_BEFORE_INCIDENT), now);
    let long = STATUS_INVESTIGATING.replace(
        "We are currently investigating connectivity issues across the network and web services.",
        &"word ".repeat(60),
    );
    let actions = core.handle(fetched(Fetch::HypixelStatus, &long), now);
    let sent = sends_over_time(&mut core, actions, now);
    // 255 bytes: the 42 bytes up to the update, 42 words and their spaces, and the 3 bytes of
    // the ellipsis.
    let expected = format!(
        "gc Hypixel status | Connectivity Issues - {}…",
        "word ".repeat(42)
    );
    assert_eq!(sent, vec![Action::SendInGame(expected)]);
}

#[test]
fn the_first_version_the_bridge_ever_reads_is_only_stored() {
    let (mut core, now) = news_core(Kept::default());
    let actions = core.handle(fetched(Fetch::SkyBlockVersion, SKYBLOCK_VERSION), now);
    assert!(
        actions.contains(&Action::Save(Part::SkyBlockVersion(Some(
            "0.28.0.12".into()
        )))),
        "{actions:?}"
    );
    assert_eq!(posts_and_lines(&mut core, actions, now), vec![]);
}

// The lastUpdated of the capture, in Unix seconds.
const VERSION_UPDATED: u64 = 1_797_528_139;

// The bridge starts this long after Hypixel updated the version, with the version before it kept.
fn core_after_update(since: Duration) -> (Core, Instant) {
    settled_core_with((
        settings()
            .with_hypixel_status(true)
            .with_skyblock_updates(true)
            .with_wall_start(unix_time(VERSION_UPDATED) + since),
        Kept {
            skyblock_version: Some("0.28.0.11".into()),
            ..Kept::default()
        },
    ))
}

#[test]
fn a_new_version_from_the_last_day_posts_once() {
    let (mut core, now) = core_after_update(Duration::from_secs(23 * 3600));
    let actions = core.handle(fetched(Fetch::SkyBlockVersion, SKYBLOCK_VERSION), now);
    assert!(
        actions.contains(&Action::Save(Part::SkyBlockVersion(Some(
            "0.28.0.12".into()
        )))),
        "{actions:?}"
    );
    // Hypixel takes four groups of digits for an IP address, so the game line has commas.
    assert_eq!(
        posts_and_lines(&mut core, actions, now),
        vec![
            card(
                GREEN,
                "SkyBlock was updated to **0.28.0.12**. Servers may restart."
            ),
            gc("SkyBlock was updated to 0,28,0,12. Servers may restart."),
        ]
    );

    let now = now + READ_INTERVAL;
    let actions = core.handle(fetched(Fetch::SkyBlockVersion, SKYBLOCK_VERSION), now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Save(Part::SkyBlockVersion(_)))),
        "{actions:?}"
    );
    assert_eq!(posts_and_lines(&mut core, actions, now), vec![]);
}

// docs/standards/answers.md rule 2: Pridge shows a line with ": " as a Discord message.
#[test]
fn news_lines_hold_no_colon_with_a_space() {
    let (mut core, now) = news_core(Kept {
        skyblock_version: Some("0.28.0.11".into()),
        ..Kept::default()
    });
    core.handle(fetched(Fetch::HypixelStatus, STATUS_BEFORE_INCIDENT), now);
    let investigating = STATUS_INVESTIGATING
        .replace("Connectivity Issues", "Network: Connectivity Issues")
        .replace("We are currently", "Update: we are currently");
    let mut actions = core.handle(fetched(Fetch::HypixelStatus, &investigating), now);
    actions.extend(core.handle(fetched(Fetch::SkyBlockVersion, SKYBLOCK_VERSION), now));
    let sent = sends_over_time(&mut core, actions, now);
    assert_eq!(sent.len(), 2, "{sent:?}");
    for action in sent {
        let Action::SendInGame(line) = action else {
            panic!("{action:?}");
        };
        assert!(!line.contains(": "), "{line}");
    }
}

// A version that changed while the bridge was down long ago, or while the news was off, is old.
#[test]
fn a_new_version_older_than_a_day_is_only_stored() {
    let (mut core, now) = core_after_update(Duration::from_secs(24 * 3600));
    let actions = core.handle(fetched(Fetch::SkyBlockVersion, SKYBLOCK_VERSION), now);
    assert!(
        actions.contains(&Action::Save(Part::SkyBlockVersion(Some(
            "0.28.0.12".into()
        )))),
        "{actions:?}"
    );
    assert_eq!(posts_and_lines(&mut core, actions, now), vec![]);
}

#[test]
fn the_news_page_says_what_each_setting_does_beside_its_value() {
    let (mut core, now) = settled_core_with(
        settings()
            .with_hypixel_status(true)
            .with_skyblock_updates(true)
            .with_patch_notes(true),
    );
    let opened = core.handle(
        super::panel::member_press("open:news", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let panel = super::panel::panel_of(&opened);
    let section = |text: &str, key: &str| Block::Section {
        text: text.into(),
        button: PanelButton {
            id: format!("cfg:{}:toggle:{key}", super::panel::PANEL),
            label: "On".into(),
            style: Style::Success,
            disabled: false,
        },
    };
    let expected = [
        section(
            "**Hypixel status**\nPosts Hypixel outages, fixes, and maintenance.",
            "hypixel_news.status",
        ),
        section(
            "**SkyBlock updates**\nPosts each new SkyBlock version.",
            "hypixel_news.skyblock_updates",
        ),
        section(
            "**Patch notes**\nPosts new SkyBlock patch notes from the Hypixel forum.",
            "hypixel_news.patch_notes",
        ),
    ];
    assert_eq!(panel.blocks[2..5], expected, "{panel:?}");
}
