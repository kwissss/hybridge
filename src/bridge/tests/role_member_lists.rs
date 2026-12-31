use super::full_syncs::read_of;
use super::roles::{
    MEMBER, MEMBERS, OFFICER, PLAIN, VERIFIED, core_with_member_list, second_read_sent, sync,
};
use super::*;

#[test]
fn the_member_list_comes_again_after_six_hours_and_only_with_a_sync() {
    let (mut core, now) = core_with_member_list();
    guild_info_sent(&mut core, now);
    // The first list went out at the login, three seconds before `now`.
    let early = now + Duration::from_secs(6 * 3600 - 4);
    assert_eq!(sends(core.handle(Event::Tick, early)), []);
    let due = now + Duration::from_secs(6 * 3600 - 3);
    let mut sent = sends(core.handle(Event::Tick, due));
    sent.extend(sends(
        core.handle(Event::Tick, due + Duration::from_secs(1)),
    ));
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );

    let (mut core, now) = connected_core();
    assert_eq!(sends(core.handle(Event::Tick, now)), []);
}

#[test]
fn a_refused_member_list_keeps_the_old_one_and_tries_again() {
    let (mut core, now) = core_with_member_list();
    guild_info_sent(&mut core, now);
    let due = now + Duration::from_secs(6 * 3600 - 2);
    let mut sent = sends(core.handle(Event::Tick, due));
    sent.extend(sends(
        core.handle(Event::Tick, due + Duration::from_secs(1)),
    ));
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    let too_fast = || line(TOO_FAST);
    // The first refusal as too fast only sends the line again.
    assert_eq!(
        sends(core.handle(too_fast(), due + Duration::from_secs(1))),
        [Action::SendInGame("g members".into())]
    );
    let later = due + Duration::from_secs(2);
    let refused = core.handle(too_fast(), later);
    assert!(
        !refused
            .iter()
            .any(|action| matches!(action, Action::SyncRoles { .. })),
        "{refused:?}"
    );
    // Steve is still known as an officer, so his demotion still syncs.
    let actions = core.handle(
        line("[VIP] Steve was demoted from Officer to Member"),
        later,
    );
    assert_eq!(
        actions[0],
        sync(
            &[VERIFIED, MEMBER, PLAIN],
            &[OFFICER],
            "Steve is Member in the guild"
        )
    );
    let retry = later + Duration::from_secs(60);
    let mut sent = sends(core.handle(Event::Tick, retry));
    sent.extend(sends(
        core.handle(Event::Tick, retry + Duration::from_secs(1)),
    ));
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
}

// A member line that no longer parses, or that the framing dropped, leaves fewer names than
// the total. Such a list would look like a guild without Steve and take his roles.
#[test]
fn a_member_list_with_a_member_line_missing_keeps_the_old_one_and_tries_again() {
    let (mut core, now) = core_with_member_list();
    let answered = second_read_sent(&mut core, now);
    let cut: Vec<&str> = MEMBERS
        .into_iter()
        .filter(|text| *text != "[VIP] Steve ●  ")
        .collect();
    let actions: Vec<Action> = (cut.iter())
        .flat_map(|text| core.handle(line(text), answered))
        .collect();
    let logged = [
        "Guild Name: Quiet Harbor Lanterns",
        "-- Guild Master --",
        "[VIP+] TIDEWATERRRRRRRR ●",
        "-- Officer --",
        "Total Members: 2",
        "Online Members: 1",
    ];
    assert_eq!(
        without_sends(without_saves(actions)),
        [Action::LogCutList(logged.map(String::from).into())]
    );
    // Steve is still known as an officer, so his demotion still syncs.
    let demoted = core.handle(
        line("[VIP] Steve was demoted from Officer to Member"),
        answered,
    );
    assert_eq!(
        demoted[0],
        sync(
            &[VERIFIED, MEMBER, PLAIN],
            &[OFFICER],
            "Steve is Member in the guild"
        )
    );
    let retry = answered + Duration::from_secs(60);
    let mut sent = sends(core.handle(Event::Tick, retry));
    sent.extend(sends(
        core.handle(Event::Tick, retry + Duration::from_secs(1)),
    ));
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    // The same cut list again logs nothing more.
    let again: Vec<Action> = (cut.iter())
        .flat_map(|text| core.handle(line(text), retry + Duration::from_secs(2)))
        .collect();
    assert_eq!(without_sends(without_saves(again)), []);
}

#[test]
fn a_whole_member_list_replaces_the_old_one() {
    let (mut core, now) = core_with_member_list();
    core.handle(Event::RoleJobDone, now);
    let answered = second_read_sent(&mut core, now);
    let demoted = MEMBERS.map(|text| match text {
        "                             -- Officer --" => "                             -- Member --",
        _ => text,
    });
    let actions: Vec<Action> = (demoted.iter())
        .flat_map(|text| core.handle(line(text), answered))
        .collect();
    assert_eq!(
        without_sends(without_saves(actions)),
        [
            read_of(&[7]),
            sync(
                &[VERIFIED, MEMBER, PLAIN],
                &[OFFICER],
                "Steve is Member in the guild"
            )
        ]
    );
}

#[test]
fn a_reconnect_reads_the_member_list_again() {
    let (mut core, now) = core_with_member_list();
    let later = now + Duration::from_secs(3600);
    core.handle(Event::Disconnected(Side::Minecraft), later);
    core.handle(Event::Connected(Side::Minecraft), later);
    let mut sent = Vec::new();
    let steps = [
        (Event::Tick, 0),
        (Event::Tick, 1),
        (line(REPEAT), 1),
        (Event::Tick, 2),
        (Event::Tick, 3),
    ];
    for (event, second) in steps {
        sent.extend(sends(
            core.handle(event, later + Duration::from_secs(second)),
        ));
    }
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
}
