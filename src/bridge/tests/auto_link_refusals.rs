use super::auto_links::{
    HYPIXEL_PLAYER, auto_settings, core_with_members, find, found, id, link, members, named, press,
};
use super::*;

fn saves_links(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|action| matches!(action, Action::Save(Part::Links(_))))
}

// The member list of a later day, whose check of PolarBlunk starts at the Hypixel profile.
fn check_on_day(core: &mut Core, start: Instant, day: u64, discord: Option<&str>) -> Vec<Action> {
    let at = start + Duration::from_secs(day * 25 * 3600);
    core.handle(Event::Tick, at);
    assert_eq!(
        members(core, at),
        [Action::Fetch(Fetch::Player(POLARBLUNK))],
        "day {day}"
    );
    core.handle(fetched(Fetch::Player(POLARBLUNK), &named(discord)), at)
}

#[test]
fn an_unlinked_auto_link_comes_back_only_after_the_profile_changes() {
    // With Steve linked, each day checks only PolarBlunk.
    let (mut core, now) = core_with_members({
        let (settings, kept) = auto_settings();
        (
            settings,
            Kept {
                links: vec![link(5, "Steve")],
                ..kept
            },
        )
    });
    core.handle(fetched(Fetch::Player(POLARBLUNK), HYPIXEL_PLAYER), now);
    core.handle(found("kwis.", Some(9)), now);
    let unlinked = core.handle(press("unlink:9", 9), now);
    assert!(saves_links(&unlinked), "{unlinked:?}");
    // The first check learns that the refusal is about kwis.
    assert_eq!(
        check_on_day(&mut core, now, 1, Some("kwis.")),
        [find("kwis.")]
    );
    let actions = core.handle(found("kwis.", Some(9)), now);
    assert!(!saves_links(&actions), "{actions:?}");
    assert!(
        actions.contains(&Action::Save(Part::LinkRefusals(vec![Refusal {
            uuid: POLARBLUNK,
            member: id(9),
            named: Some("kwis.".into()),
        }]))),
        "{actions:?}"
    );
    // The same name needs no search at all.
    let same = check_on_day(&mut core, now, 2, Some("kwis."));
    assert!(!same.contains(&find("kwis.")), "{same:?}");
    // Another name ends the refusal, so a later return to kwis. links again.
    let other = check_on_day(&mut core, now, 3, Some("polar"));
    assert!(
        other.contains(&Action::Save(Part::LinkRefusals(Vec::new()))),
        "{other:?}"
    );
    assert!(other.contains(&find("polar")), "{other:?}");
    core.handle(found("polar", None), now);
    assert_eq!(
        check_on_day(&mut core, now, 4, Some("kwis.")),
        [find("kwis.")]
    );
    let relinked = core.handle(found("kwis.", Some(9)), now);
    assert!(saves_links(&relinked), "{relinked:?}");
}

#[test]
fn a_failed_search_keeps_the_refusal() {
    let (mut core, now) = core_with_members({
        let (settings, kept) = auto_settings();
        (
            settings,
            Kept {
                links: vec![link(5, "Steve")],
                ..kept
            },
        )
    });
    core.handle(fetched(Fetch::Player(POLARBLUNK), HYPIXEL_PLAYER), now);
    core.handle(found("kwis.", Some(9)), now);
    core.handle(press("unlink:9", 9), now);
    assert_eq!(
        check_on_day(&mut core, now, 1, Some("kwis.")),
        [find("kwis.")]
    );
    let failed = Event::MemberFound {
        server: None,
        username: "kwis.".into(),
        search: MemberSearch::Failed,
    };
    assert_eq!(core.handle(failed, now), []);
    // The next check still knows the refusal, so the same member is not linked again.
    assert_eq!(
        check_on_day(&mut core, now, 2, Some("kwis.")),
        [find("kwis.")]
    );
    let actions = core.handle(found("kwis.", Some(9)), now);
    assert!(!saves_links(&actions), "{actions:?}");
}
