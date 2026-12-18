use super::auto_links::{MOJANG_STEVE, STEVE};
use super::moderation::KICKED;
use super::*;

fn steve_seen(at: u64) -> Seen {
    Seen {
        uuid: STEVE.into(),
        at: std::time::UNIX_EPOCH + Duration::from_secs(at),
    }
}

fn stored(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::Save(Part::LastSeen(_))))
        .collect()
}

fn mojang_steve() -> Event {
    fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE)
}

#[test]
fn chat_and_logins_set_the_last_seen_time_by_uuid() {
    let cases = [
        ("guild chat", "Guild > [VIP] Steve [Member]: hi"),
        ("officer chat", "Officer > [VIP] Steve [Officer]: hi"),
        ("login", "Guild > Steve joined."),
        // The time of the logout is the last time the member was in the game.
        ("logout", "Guild > Steve left."),
    ];
    for (name, text) in cases {
        let (mut core, now) = ready_core();
        let actions = core.handle(line(text), now);
        assert!(
            actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
            "{name}: {actions:?}"
        );
        // The time is the one of the line, not of Mojang's answer.
        let answered = core.handle(mojang_steve(), now + Duration::from_secs(5));
        assert_eq!(
            stored(answered),
            [Action::Save(Part::LastSeen(vec![steve_seen(
                1_700_000_002
            )]))],
            "{name}"
        );
    }
}

#[test]
fn a_known_uuid_keeps_its_row_under_a_new_name() {
    let (mut core, now) = connected_core_with(seen_members(&[(STEVE, "OldSteve", 1_600_000_000)]));
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
    assert_eq!(
        stored(core.handle(mojang_steve(), now)),
        [Action::Save(Part::LastSeen(vec![steve_seen(
            1_700_000_002
        )]))]
    );
}

#[test]
fn the_bridge_account_needs_no_last_seen_time() {
    let (mut core, now) = ready_core();
    let actions = core.handle(line("Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: Alice: hi"), now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Fetch(_))),
        "{actions:?}"
    );
}

#[test]
fn a_member_who_leaves_the_guild_loses_their_row() {
    let cases = [("left", "[VIP] Steve left the guild!"), ("kicked", KICKED)];
    for (name, text) in cases {
        let (mut core, now) = connected_core_with(seen_members(&[(STEVE, "Steve", 1_600_000_000)]));
        // The directory names Steve, so the leave needs no Mojang request.
        let actions = core.handle(line(text), now);
        assert!(
            !actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
            "{name}"
        );
        assert_eq!(
            stored(actions),
            [Action::Save(Part::LastSeen(Vec::new()))],
            "{name}"
        );
    }
}

#[test]
fn a_login_of_a_player_whom_mojang_cannot_name_sets_no_time() {
    let (mut core, now) = ready_core();
    core.handle(line("Guild > Steve joined."), now);
    assert_eq!(stored(core.handle(no_player("steve"), now)), []);
}
