use super::auto_links::{MOJANG_STEVE, STEVE, link};
use super::*;

// Before links, notices, refusals, and mutes held the UUID, the store held only the name. The
// Discord author of `message` is 9.
fn old(player: &str) -> Kept {
    let row = |kind| OldRow {
        name: player.into(),
        kind,
    };
    Kept {
        old_rows: vec![
            row(OldKind::Link(NonZeroU64::new(9).unwrap())),
            row(OldKind::LinkNotice(NonZeroU64::new(9).unwrap())),
            OldRow {
                name: player.to_ascii_lowercase(),
                kind: OldKind::Mute(Duration::from_secs(600)),
            },
        ],
        ..Kept::default()
    }
}

fn saves(actions: &[Action]) -> Vec<&Part> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Save(part) => Some(part),
            _ => None,
        })
        .collect()
}

fn steve_named(at: SystemTime) -> Part {
    Part::PlayerNames(vec![PlayerName {
        uuid: STEVE.into(),
        name: "Steve".into(),
        at,
    }])
}

#[test]
fn old_rows_get_their_uuid_from_mojang_at_start() {
    let mut core = core_from(old("Steve"));
    let start = Instant::now();
    let actions = core.handle(Event::Tick, start);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{actions:?}"
    );
    let later = start + Duration::from_secs(60);
    let actions = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        later,
    );
    assert_eq!(
        saves(&actions),
        [
            &steve_named(wall(60)),
            &Part::Links(vec![link(9, "Steve")]),
            &Part::LinkNotices(vec![link(9, "Steve")]),
            &Part::Mutes(vec![(STEVE.into(), Duration::from_secs(540))]),
            &Part::OldRows(Vec::new()),
        ],
        "{actions:?}"
    );
}

#[test]
fn an_old_row_of_a_player_that_the_bridge_saw_needs_no_mojang() {
    let mut core = core_from(Kept {
        last_seen: vec![Seen {
            uuid: STEVE.into(),
            name: "Steve".into(),
            at: wall(0),
        }],
        ..old("Steve")
    });
    let actions = core.handle(Event::Tick, Instant::now());
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Fetch(_))),
        "{actions:?}"
    );
    assert_eq!(saves(&actions).len(), 4, "{actions:?}");
    assert!(actions.contains(&Action::Save(Part::Links(vec![link(9, "Steve")]))));
}

#[test]
fn an_old_refusal_gets_the_uuid() {
    let mut core = core_from(Kept {
        old_rows: vec![OldRow {
            name: "Steve".into(),
            kind: OldKind::Refusal {
                member: NonZeroU64::new(9).unwrap(),
                named: Some("steve.".into()),
            },
        }],
        ..Kept::default()
    });
    let now = Instant::now();
    core.handle(Event::Tick, now);
    let actions = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    assert_eq!(
        saves(&actions),
        [
            &steve_named(wall(0)),
            &Part::LinkRefusals(vec![Refusal {
                uuid: STEVE.into(),
                member: NonZeroU64::new(9).unwrap(),
                named: Some("steve.".into()),
            }]),
            &Part::OldRows(Vec::new()),
        ],
        "{actions:?}"
    );
}

// A link that the member made since then wins over the old one.
#[test]
fn an_old_link_does_not_replace_a_newer_link() {
    let mut core = core_from(Kept {
        links: vec![link(9, "Alex")],
        ..old("Steve")
    });
    let now = Instant::now();
    core.handle(Event::Tick, now);
    let actions = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Save(Part::Links(_)))),
        "{actions:?}"
    );
    assert!(actions.contains(&Action::Save(Part::OldRows(Vec::new()))));
}

// Mojang knows no player named Ghost, so the rows go, and the admins hear which ones.
#[test]
fn an_old_row_of_a_name_without_a_player_is_dropped_with_an_alert() {
    let (mut core, now) = connected_core_with(old("Ghost"));
    let actions = core.handle(
        fetched_with_limit(Fetch::UuidOfName("ghost".into()), 404, "", None),
        now,
    );
    assert_eq!(
        actions,
        [
            alert(
                "Hybridge dropped the link of <@9>, the auto-link notice of <@9> and a game mute, which it kept under the name ghost, because Mojang knows no player of that name.",
                RED
            ),
            Action::Save(Part::OldRows(Vec::new())),
        ]
    );
    assert_eq!(core.handle(discord("Alice", "hi"), now), [gc("Alice: hi")]);
}

// Without an answer from Mojang, the rows stay in the store for the next start, and nothing
// matches them by name meanwhile.
#[test]
fn an_old_row_without_an_answer_waits_for_the_next_start() {
    let (mut core, now) = connected_core_with(old("Ghost"));
    let actions = core.handle(
        fetched_with_limit(Fetch::UuidOfName("ghost".into()), 500, "", None),
        now,
    );
    assert_eq!(
        actions,
        [alert(
            "Hybridge could not find the UUID of ghost, so the links and mutes that it kept under that name do nothing until the next start tries again. The Mojang API is not available. Try again later.",
            YELLOW
        )]
    );
    assert_eq!(core.handle(discord("Alice", "hi"), now), [gc("Alice: hi")]);
}

// The store gets the old rows whole, so the rows that still wait for an answer stay in it, with
// the time left on the mute counted from now.
#[test]
fn rows_without_an_answer_stay_when_other_rows_go() {
    let mut kept = old("Ghost");
    kept.old_rows.push(OldRow {
        name: "Nobody".into(),
        kind: OldKind::Link(NonZeroU64::new(8).unwrap()),
    });
    let (mut core, now) = connected_core_with(kept);
    core.handle(
        fetched_with_limit(Fetch::UuidOfName("ghost".into()), 500, "", None),
        now,
    );
    let actions = core.handle(
        fetched_with_limit(Fetch::UuidOfName("nobody".into()), 404, "", None),
        now,
    );
    let mut waiting = old("Ghost").old_rows;
    waiting[2].kind = OldKind::Mute(Duration::from_secs(598));
    assert_eq!(saves(&actions), [&Part::OldRows(waiting)], "{actions:?}");
}
