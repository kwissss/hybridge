use super::auto_links::{MOJANG_STEVE, STEVE, link};
use super::*;

// Before links held the UUID, the store held only the name. The Discord author of `message` is 9.
fn named(player: &str) -> Settings {
    let link = Link {
        uuid: None,
        ..link(9, player)
    };
    Settings {
        links: vec![link.clone()],
        link_notices: vec![link],
        mutes: vec![(player.to_ascii_lowercase(), Duration::from_secs(600))],
        ..settings()
    }
}

fn steve_by_uuid() -> Link {
    Link {
        discord: NonZeroU64::new(9).unwrap(),
        uuid: Some(STEVE.into()),
        minecraft: "Steve".into(),
    }
}

fn saves(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| {
            matches!(
                action,
                Action::SaveLinks(_) | Action::SaveLinkNotices(_) | Action::SaveMutes(_)
            )
        })
        .collect()
}

#[test]
fn stored_names_get_their_uuid_from_mojang_at_start() {
    let mut core = Core::new(named("Steve"));
    let start = Instant::now();
    let actions = core.handle(Event::Tick, start);
    assert!(
        actions.contains(&Action::Fetch(Fetch::Uuid("steve".into()))),
        "{actions:?}"
    );
    let later = start + Duration::from_secs(60);
    let actions = core.handle(fetched(Fetch::Uuid("steve".into()), MOJANG_STEVE), later);
    assert_eq!(
        saves(&actions),
        [
            &Action::SaveLinks(vec![steve_by_uuid()]),
            &Action::SaveLinkNotices(vec![steve_by_uuid()]),
            &Action::SaveMutes(vec![(STEVE.into(), Duration::from_secs(540))]),
        ],
        "{actions:?}"
    );
}

#[test]
fn a_stored_name_that_the_bridge_saw_needs_no_mojang() {
    let mut core = Core::new(Settings {
        last_seen: vec![Seen {
            uuid: STEVE.into(),
            name: "Steve".into(),
            at: wall(0),
        }],
        ..named("Steve")
    });
    let actions = core.handle(Event::Tick, Instant::now());
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Fetch(_))),
        "{actions:?}"
    );
    assert_eq!(saves(&actions).len(), 3, "{actions:?}");
    assert!(actions.contains(&Action::SaveLinks(vec![steve_by_uuid()])));
}

// Mojang knows no player named Ghost, so the rows keep the name and still work.
#[test]
fn a_stored_name_without_a_uuid_stays_and_is_logged() {
    let (mut core, now) = connected_core_with(named("Ghost"));
    let actions = core.handle(
        fetched_with_limit(Fetch::Uuid("ghost".into()), 404, "", None),
        now,
    );
    assert_eq!(
        actions,
        [Action::Alert {
            channel: Some(LOG_CHANNEL),
            embed: Embed {
                author: None,
                icon_url: None,
                color: YELLOW,
                description: "The links and mutes of ghost stay under the name, because the player directory found no UUID. No player is named ghost.".into(),
                fields: Vec::new(),
            },
        }]
    );
    let actions = core.handle(discord("Alice", "hi"), now);
    assert!(actions.contains(&rejected(MESSAGE_ID)), "{actions:?}");
}
