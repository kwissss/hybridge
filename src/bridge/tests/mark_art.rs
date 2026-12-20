use super::head_emojis::listed;
use super::marks::{fresh_core, uploaded, uploads};
use super::*;

type MarkArt = Vec<(NonZeroU64, String)>;

// A first start uploads every mark. Each mark's ID, and the art that the core keeps for them.
fn first_start() -> (Vec<(Mark, u64)>, MarkArt) {
    let mut core = fresh_core();
    let now = Instant::now();
    let actions = core.handle(listed(&[]), now);
    let marks: Vec<(Mark, u64)> = uploads(&actions)
        .into_iter()
        .zip(9_000_001..)
        .map(|(action, id)| match action {
            Action::UploadMark { mark, .. } => (*mark, id),
            _ => unreachable!(),
        })
        .collect();
    let mut kept = Vec::new();
    for (mark, id) in &marks {
        for action in core.handle(uploaded(*mark, Some(*id)), now) {
            if let Action::Save(Part::MarkArt(rows)) = action {
                kept = rows;
            }
        }
    }
    (marks, kept)
}

#[test]
fn a_mark_with_the_art_that_the_bridge_uploaded_stays() {
    let (marks, art) = first_start();
    assert_eq!(art.len(), Mark::ALL.len());
    let mut core = core_from((
        Settings::default(),
        Kept {
            mark_art: art,
            ..Kept::default()
        },
    ));
    let names: Vec<(&str, u64)> = marks.iter().map(|(mark, id)| (mark.name(), *id)).collect();
    let actions = core.handle(listed(&names), Instant::now());
    assert_eq!(uploads(&actions), Vec::<&Action>::new());
}

// The online mark has art from an older version, and the bridge knows no art of the offline
// mark. Each is deleted and uploaded again under its name.
#[test]
fn a_mark_with_other_art_is_uploaded_again() {
    let mut core = core_from((
        Settings::default(),
        Kept {
            mark_art: vec![(
                NonZeroU64::new(7_000_004).unwrap(),
                "0000000000000000".into(),
            )],
            ..Kept::default()
        },
    ));
    let actions = core.handle(
        listed(&[("online", 7_000_004), ("offline", 7_000_005)]),
        Instant::now(),
    );
    let again = [(Mark::Online, 7_000_004), (Mark::Offline, 7_000_005)].map(|(mark, id)| {
        Action::UploadMark {
            mark,
            replaces: NonZeroU64::new(id),
        }
    });
    let uploads = uploads(&actions);
    assert!(
        again.iter().all(|action| uploads.contains(&action)),
        "{actions:?}"
    );
}

// The app is full, and each mark that goes up again frees its own place, so no head goes.
#[test]
fn a_mark_that_is_uploaded_again_takes_no_place_of_a_head() {
    let heads: Vec<String> = (1..=2000 - Mark::ALL.len())
        .map(|n| format!("{n:032x}"))
        .collect();
    let mut emojis: Vec<(&str, u64)> = Mark::ALL
        .iter()
        .map(|mark| mark.name())
        .zip(7_100_000..)
        .collect();
    emojis.extend(heads.iter().map(String::as_str).zip(5000..));
    let mut core = fresh_core();
    let actions = core.handle(listed(&emojis), Instant::now());
    let replaced: Vec<Option<u64>> = uploads(&actions)
        .iter()
        .map(|action| match action {
            Action::UploadMark { replaces, .. } => replaces.map(NonZeroU64::get),
            _ => None,
        })
        .collect();
    let own: Vec<Option<u64>> = (7_100_000..7_100_000 + Mark::ALL.len() as u64)
        .map(Some)
        .collect();
    assert_eq!(replaced, own);
}
