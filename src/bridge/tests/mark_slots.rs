use super::head_emojis::listed;
use super::marks::{DONE_ID, MARKS, NEXT_ID, TODO_ID, fresh_core, uploaded, uploads};
use super::page_marks::PAGE_MARKS;
use super::*;

// Discord's limit counts every emoji of the app, and only a head makes room for a head. The app
// lacks the three setup marks, which take the last free places.
#[test]
fn a_head_never_takes_the_place_of_a_mark() {
    let others: Vec<String> = (0..1960).map(|n| format!("logo{n}")).collect();
    let mut emojis: Vec<(&str, u64)> = [&MARKS[3..], &PAGE_MARKS].concat();
    emojis.extend(others.iter().map(String::as_str).zip(1000..));
    emojis.extend([(ALEX.as_str(), 1), (BOB.as_str(), 2)]);
    let start = (
        settings().with_login_notices(LoginNotices::On),
        seen_members(&[(STEVE, "Steve", 1_600_000_000)]),
    );
    let (mut core, now) = ready_core_with(start);
    core.handle(listed(&emojis), now);
    for (mark, id) in [
        (Mark::SetupDone, DONE_ID),
        (Mark::SetupToDo, TODO_ID),
        (Mark::SetupNext, NEXT_ID),
    ] {
        core.handle(uploaded(mark, Some(id)), now);
    }
    let actions = core.handle(line("Guild > Steve joined."), now);
    let heads: Vec<&Action> = actions
        .iter()
        .filter(|action| matches!(action, Action::UploadHeadEmoji { .. }))
        .collect();
    let [Action::UploadHeadEmoji { replaces, .. }] = heads[..] else {
        panic!("{actions:?}");
    };
    let replaced = replaces.map(NonZeroU64::get);
    assert!(
        replaced.is_some_and(|id| ![DONE_ID, TODO_ID, NEXT_ID].contains(&id)),
        "{replaced:?}"
    );
}

fn heads(count: u64) -> Vec<(String, u64)> {
    (1..=count).map(|n| (format!("{n:032x}"), n)).collect()
}

fn as_listed(heads: &[(String, u64)]) -> Vec<(&str, u64)> {
    heads
        .iter()
        .map(|(name, id)| (name.as_str(), *id))
        .collect()
}

// A long run fills the app with heads, and a mark is no less needed than a head.
#[test]
fn when_heads_fill_the_app_each_mark_takes_the_place_of_a_head() {
    let mut core = fresh_core();
    let heads = heads(2000);
    let actions = core.handle(listed(&as_listed(&heads)), Instant::now());
    let mut replaced: Vec<u64> = uploads(&actions)
        .iter()
        .filter_map(|action| match action {
            Action::UploadMark {
                replaces: Some(head),
                ..
            } => Some(head.get()),
            _ => None,
        })
        .collect();
    replaced.sort_unstable();
    replaced.dedup();
    assert_eq!(replaced.len(), Mark::ALL.len(), "{actions:?}");
    assert_eq!(uploads(&actions).len(), Mark::ALL.len(), "{actions:?}");
}

// The marks take the 38 free places, so Steve's head needs a head's place while they upload.
#[test]
fn marks_that_upload_count_against_the_limit() {
    let mut start = heads(1961);
    start.push((ALEX.as_str().into(), 7));
    let (mut core, now) = ready_core_with((
        settings().with_login_notices(LoginNotices::On),
        seen_members(&[(STEVE, "Steve", 1_600_000_000)]),
    ));
    let actions = core.handle(listed(&as_listed(&start)), now);
    let marks = uploads(&actions);
    assert_eq!(marks.len(), Mark::ALL.len(), "{actions:?}");
    assert!(
        marks
            .iter()
            .all(|action| matches!(action, Action::UploadMark { replaces: None, .. })),
        "{actions:?}"
    );
    let joined = core.handle(line("Guild > Steve joined."), now);
    let head = joined.iter().find_map(|action| match action {
        Action::UploadHeadEmoji { replaces, .. } => Some(*replaces),
        _ => None,
    });
    assert!(
        head.is_some_and(|replaces| replaces.is_some()),
        "{joined:?}"
    );
}
