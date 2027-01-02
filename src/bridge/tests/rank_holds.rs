use super::auto_rank_runs::{logged_in, on, read_list};
use super::auto_ranks::{MOJANG_DAVE, joined_days_ago, list_with_dave, rule};
use super::members_page::{feed, list_of, listed};
use super::moderation::officer_slash;
use super::panel::{member_press, panel_of, panel_press, text};
use super::restarts::Folder;
use super::*;
use crate::store::Store;

const DAY: Duration = Duration::from_secs(86_400);
const DEMOTED: &str = "[MVP] Carl was demoted from Elite to Member";

// Nobody has the days for Elite. Carl has them for Officer, also a day after he comes back, and
// Alex and Bob joined today.
fn started() -> (Settings, Kept) {
    let (settings, kept) = on(vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(1_000), None),
        rule("Officer", None, Some(1), None),
    ]);
    let kept = Kept {
        last_rank_run: Some(wall(0)),
        role_permissions: ranked_kept().role_permissions,
        join_dates: joined_days_ago(&[(CARL, 231), (ALEX, 0), (BOB, 0)]),
        ..kept
    };
    (settings, kept)
}

fn list_with_carl_as(rank: &str) -> Vec<Event> {
    let mut lines = vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Officer --"),
        listed("[VIP] Steve ●  ", &[false]),
        line("                             -- Elite --"),
    ];
    if rank == "Elite" {
        lines.push(listed("[MVP] Carl ●  ", &[false]));
        lines.push(line("                             -- Member --"));
        lines.push(listed("[MVP+] Alex ●  Bob ●  ", &[false, false]));
    } else {
        lines.push(line("                             -- Member --"));
        let members = "[MVP+] Alex ●  Bob ●  [MVP] Carl ●  ";
        lines.push(listed(members, &[false, false, false]));
    }
    list_of(lines)
}

// What the run of the next day sends to the game about Carl.
fn next_run(core: &mut Core, now: Instant, carl: &str) -> Vec<Action> {
    let due = now + DAY;
    let started = core.handle(Event::Tick, due);
    let (later, ended) = read_list(core, started, due, list_with_carl_as(carl));
    (sends_over_time(core, ended, later).into_iter())
        .filter(|sent| matches!(sent, Action::SendInGame(line) if line.contains(CARL.as_str())))
        .collect()
}

fn promotes_carl() -> [Action; 1] {
    [Action::SendInGame(format!("g setrank {CARL} Officer"))]
}

#[test]
fn the_next_run_leaves_a_member_whom_somebody_demoted() {
    let cases = [
        ("in the game", None),
        ("/demote", Some(officer_slash("demote", &["Carl"], "t1"))),
        (
            "/setrank",
            Some(officer_slash("setrank", &["Carl", "Member"], "t1")),
        ),
    ];
    for (name, command) in cases {
        let (mut core, now, _) = logged_in(started());
        if let Some(command) = command {
            let ran = core.handle(command, now);
            assert_eq!(sends_over_time(&mut core, ran, now).len(), 1, "{name}");
        }
        let later = now + Duration::from_secs(6);
        core.handle(line(DEMOTED), later);
        assert_eq!(next_run(&mut core, later, "Member"), [], "{name}");
    }
}

#[test]
fn a_promotion_or_a_leave_ends_the_hold() {
    let promoted = "[MVP] Carl was promoted from Member to Elite";
    let left = "[MVP] Carl left the guild!";
    let kicked = "[MVP] Carl was kicked from the guild by [VIP] Steve!";
    let joined = "[MVP] Carl joined the guild!";
    let cases: [(&str, &[&str], &str, bool); 5] = [
        ("still held", &[], "Member", false),
        ("promoted", &[promoted], "Elite", true),
        ("left and came back", &[left, joined], "Member", true),
        ("kicked and came back", &[kicked, joined], "Member", true),
        // The leave came while the bridge was offline.
        ("joined", &[joined], "Member", true),
    ];
    for (name, lines, rank, moves_up) in cases {
        let (mut core, now, _) = logged_in(started());
        core.handle(line(DEMOTED), now);
        for text in lines {
            core.handle(line(text), now);
        }
        // After a leave, the bridge asks Mojang again who the name belongs to.
        let mojang = format!(r#"{{"id":"{CARL}","name":"Carl"}}"#);
        core.handle(fetched(Fetch::UuidOfName("carl".into()), &mojang), now);
        // A join sends a read of the member list for the new member's rank.
        let later = now + Duration::from_secs(17);
        if lines.contains(&joined) {
            let read = core.handle(Event::Tick, now + Duration::from_secs(11));
            let read = sends_over_time(&mut core, read, now + Duration::from_secs(11));
            assert_eq!(read, [Action::SendInGame("g members".into())], "{name}");
            feed(&mut core, list_with_carl_as(rank), later);
        }
        let sent = next_run(&mut core, later, rank);
        match moves_up {
            true => assert_eq!(sent, promotes_carl(), "{name}"),
            false => assert_eq!(sent, [], "{name}"),
        }
    }
}

// Alex and Carl move up in the first run, and only the line of Alex is out when a demotion comes.
pub(super) fn run_with_two_promotions() -> (Core, Instant) {
    let (settings, kept) = started();
    let mut rules = kept.rank_rules.clone();
    rules[1].days = Some(100);
    rules[2].days = Some(200);
    let start = Kept {
        last_rank_run: None,
        rank_rules: rules,
        join_dates: joined_days_ago(&[(CARL, 231), (ALEX, 150), (BOB, 10)]),
        ..kept
    };
    let (mut core, now, started) = logged_in((settings, start));
    let (later, ended) = read_list(&mut core, started, now, list_with_carl_as("Elite"));
    assert_eq!(
        sends(ended),
        [Action::SendInGame(format!("g setrank {ALEX} Elite"))]
    );
    (core, later)
}

#[test]
fn a_demotion_takes_back_the_promotion_of_a_run_that_still_waits() {
    let (mut core, now) = run_with_two_promotions();
    let demoted = core.handle(line(DEMOTED), now);
    assert_eq!(sends_over_time(&mut core, demoted, now), []);
    let page = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    let page = text(panel_of(&core.handle(page, now)));
    assert!(page.ends_with("\nCarl"), "{page}");
}

#[test]
fn a_demotion_keeps_a_rank_change_that_an_officer_asked_for() {
    let (mut core, now) = run_with_two_promotions();
    core.handle(officer_slash("setrank", &["Carl", "Member"], "t1"), now);
    let demoted = core.handle(line(DEMOTED), now);
    assert_eq!(
        sends_over_time(&mut core, demoted, now),
        [Action::SendInGame(format!("g setrank {CARL} Member"))]
    );
}

// Hypixel has the line already, so the member moves up after all.
#[test]
fn a_promotion_that_went_out_before_the_demotion_ends_the_hold() {
    let (mut core, now) = run_with_two_promotions();
    let later = now + Duration::from_secs(1);
    let ticked = core.handle(Event::Tick, later);
    assert_eq!(sends_over_time(&mut core, ticked, later), promotes_carl());
    core.handle(line(DEMOTED), later);
    let promoted = "[MVP] Carl was promoted from Member to Officer";
    let up = core.handle(line(promoted), later);
    assert!(up.contains(&hold_ended(CARL)), "{up:?}");
}

#[test]
fn a_demotion_is_no_answer_to_a_promotion_that_went_out() {
    let (mut core, now) = run_with_two_promotions();
    core.handle(line("[MVP+] Alex was promoted from Member to Elite"), now);
    let later = now + Duration::from_secs(1);
    assert_eq!(sends(core.handle(Event::Tick, later)), promotes_carl());
    let demoted = core.handle(line(DEMOTED), later);
    assert!(
        !format!("{demoted:?}").contains("Member promoted"),
        "{demoted:?}"
    );
    let too_fast = Event::ChatLine(ChatText {
        text: TOO_FAST.into(),
        colors: vec![(0, 0xFF5555)],
        sender: None,
    });
    let refused = core.handle(too_fast, later);
    assert_eq!(sends_over_time(&mut core, refused, later), []);
}

// The rank of the waiting line can be lower than the officer's, and automatic ranks only go up.
#[test]
fn a_promotion_by_an_officer_takes_back_the_one_that_still_waits() {
    let (mut core, now) = run_with_two_promotions();
    let promoted = core.handle(line("[MVP] Carl was promoted from Elite to Officer"), now);
    assert_eq!(sends_over_time(&mut core, promoted, now), []);
}

#[test]
fn a_promotion_that_went_out_is_answered_by_the_line_with_its_rank() {
    let (mut core, now) = run_with_two_promotions();
    let other = core.handle(line("[MVP+] Alex was promoted from Member to Officer"), now);
    assert!(
        !format!("{other:?}").contains("Member promoted"),
        "{other:?}"
    );
    let lowered = core.handle(line("[MVP+] Alex was demoted from Officer to Elite"), now);
    assert!(
        format!("{lowered:?}").contains("**By** · Automatic ranks"),
        "{lowered:?}"
    );
}

fn hold_ended(uuid: PlayerUuid) -> Action {
    Action::Save(Part::RankHolds(RowChanges {
        written: vec![],
        removed: vec![uuid],
    }))
}

#[test]
fn the_line_of_a_leave_or_a_kick_ends_the_hold_at_once() {
    let lines = [
        "[MVP] Carl left the guild!",
        "[MVP] Carl was kicked from the guild by [VIP] Steve!",
    ];
    for text in lines {
        let (mut core, now, _) = logged_in(started());
        core.handle(line(DEMOTED), now);
        let left = core.handle(line(text), now);
        assert!(left.contains(&hold_ended(CARL)), "{text}: {left:?}");
    }
}

#[test]
fn a_hold_survives_a_restart() {
    let folder = Folder::new("rank-holds");
    let database = folder.0.join("hybridge.db");
    let store = Store::open(&database).unwrap();
    let (mut core, now, _) = logged_in(started());
    for action in core.handle(line(DEMOTED), now) {
        if let Action::Save(part) = action {
            store.save(&part, wall(4)).unwrap();
        }
    }
    drop(store);

    let restarted = |rank_holds| {
        let (settings, kept) = started();
        let (mut core, now, _) = logged_in((settings, Kept { rank_holds, ..kept }));
        next_run(&mut core, now, "Member")
    };
    let store = Store::open(&database).unwrap();
    assert_eq!(restarted(store.kept(wall(5)).unwrap().rank_holds), []);
    assert_eq!(restarted(Vec::new()), promotes_carl());
}

#[test]
fn a_member_list_without_a_held_member_ends_their_hold() {
    let gone = player_uuid("0123456789abcdef0123456789abcdef");
    let (settings, kept) = started();
    let rank_holds = vec![CARL, gone];
    let (_, _, listed) = logged_in((settings, Kept { rank_holds, ..kept }));
    let saves: Vec<&Action> = listed
        .iter()
        .filter(|action| matches!(action, Action::Save(Part::RankHolds(_))))
        .collect();
    assert_eq!(saves, [&hold_ended(gone)]);
}

#[test]
fn a_pending_name_in_the_list_keeps_the_hold_until_its_lookup() {
    let gone = player_uuid("0123456789abcdef0123456789abcdef");
    let (settings, kept) = started();
    let rank_holds = vec![gone];
    let (mut core, now) = connected_core_with((settings, Kept { rank_holds, ..kept }));
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let ended = hold_ended(gone);
    let listed = feed(&mut core, list_with_dave(), now);
    assert!(!listed.contains(&ended), "{listed:?}");
    let found = core.handle(fetched(Fetch::UuidOfName("dave".into()), MOJANG_DAVE), now);
    assert!(found.contains(&ended), "{found:?}");
}

#[test]
fn the_page_and_the_preview_show_the_held_members() {
    let (mut core, now, _) = logged_in(started());
    let open = |core: &mut Core, token: &str| {
        let opened = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, token);
        text(panel_of(&core.handle(opened, now)))
    };
    assert!(!open(&mut core, "t1").contains("On hold"));
    core.handle(line(DEMOTED), now);
    core.handle(line("[VIP] Bob was demoted from Elite to Member"), now);
    let page = open(&mut core, "t2");
    assert!(
        page.ends_with(
            "### On hold\n\
             These members were demoted, so automatic ranks skip them until somebody promotes them.\n\
             Bob, Carl"
        ),
        "{page}"
    );
    let saved = core.handle(panel_press("auto_ranks:save", &[], "b1"), now);
    let preview = text(panel_of(&saved));
    assert!(
        preview.contains("**Nobody would move up now.**"),
        "{preview}"
    );
    let rows = "\nBob · Member · on hold after a demotion\n\
                Carl · Member · on hold after a demotion";
    assert!(preview.contains(rows), "{preview}");
}
