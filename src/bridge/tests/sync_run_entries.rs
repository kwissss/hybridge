// The entry about the end of a sync run, after each way in which a member's sync can fail.
use super::panel::{open, panel_press};
use super::player_links::{directory_knows, link};
use super::roles::manage_roles;
use super::*;

type Facts = &'static [(&'static str, &'static str)];

const OLD_ROLE: u64 = 31;
const NEW_ROLE: u64 = 32;

fn id(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

// A run over these members, with the Discord IDs from 7 on, in which each sync gives the new role
// and takes the old one.
fn running(players: &[&str]) -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = connected_core_with((
        settings().with_verified_role(Some(id(OLD_ROLE))),
        Kept {
            links: (7..)
                .zip(players)
                .map(|(member, player)| link(member, player))
                .collect(),
            player_names: directory_knows(players),
            ..Kept::default()
        },
    ));
    core.handle(manage_roles(true), now);
    open(&mut core, now);
    core.handle(panel_press("area:roles", &[], "b0"), now);
    let started = core.handle(
        panel_press("set:discord.verified_role", &[&NEW_ROLE.to_string()], "b1"),
        now,
    );
    (core, now, started)
}

fn answer(member: u64, given: RoleResult, taken: RoleResult) -> Event {
    Event::MemberSynced {
        server: Some(SERVER),
        member: id(member),
        in_run: true,
        outcome: SyncOutcome::Answered {
            given: vec![(id(NEW_ROLE), given)],
            taken: vec![(id(OLD_ROLE), taken)],
            nickname: NicknameResult::Done,
        },
    }
}

fn not_on_server(member: u64) -> Event {
    Event::MemberSynced {
        server: Some(SERVER),
        member: id(member),
        in_run: true,
        outcome: SyncOutcome::NotOnServer,
    }
}

fn ended(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| matches!(action, Action::Audit { .. }))
        .collect()
}

#[test]
fn each_kind_of_failure_has_a_fact_of_its_own() {
    use RoleResult::{Done, Failed, Refused};
    const TO_DO: (&str, &str) = ("What to do", "Change these roles by hand.");
    let done = || answer(7, Done, Done);
    let cases: [(&str, Vec<Event>, u32, Facts); 7] = [
        (
            "no failure",
            vec![done(), answer(8, Done, Done), answer(9, Done, Done)],
            GREEN,
            &[("Members checked", "3")],
        ),
        (
            "not on the server",
            vec![done(), not_on_server(8), answer(9, Done, Done)],
            YELLOW,
            &[("Members checked", "3"), ("Not on the server", "Alex")],
        ),
        (
            "a refusal",
            vec![done(), answer(8, Done, Refused), answer(9, Done, Done)],
            YELLOW,
            &[
                ("Members checked", "3"),
                ("Refused by Discord", "<@&31> for <@8> (Alex)"),
                TO_DO,
            ],
        ),
        (
            "two refused roles of one member",
            vec![done(), answer(8, Refused, Refused), answer(9, Done, Done)],
            YELLOW,
            &[
                ("Members checked", "3"),
                ("Refused by Discord", "<@&32>, <@&31> for <@8> (Alex)"),
                TO_DO,
            ],
        ),
        (
            "another failure",
            vec![done(), answer(8, Failed, Done), answer(9, Done, Done)],
            YELLOW,
            &[("Members checked", "3"), ("Not changed", "Alex")],
        ),
        (
            "a refusal and another failure of one member",
            vec![done(), answer(8, Failed, Refused), answer(9, Done, Done)],
            YELLOW,
            &[
                ("Members checked", "3"),
                ("Refused by Discord", "<@&31> for <@8> (Alex)"),
                ("Not changed", "Alex"),
                TO_DO,
            ],
        ),
        (
            "all together",
            vec![
                not_on_server(7),
                answer(8, Refused, Done),
                answer(9, Failed, Done),
            ],
            YELLOW,
            &[
                ("Members checked", "3"),
                ("Not on the server", "Steve"),
                ("Refused by Discord", "<@&32> for <@8> (Alex)"),
                ("Not changed", "\\_Bob\\_"),
                TO_DO,
            ],
        ),
    ];
    for (label, answers, color, facts) in cases {
        let (mut core, now, _) = running(&["Steve", "Alex", "_Bob_"]);
        let mut last = Vec::new();
        for answer in answers {
            last = core.handle(answer, now);
        }
        let entry = log_entry("🎭", "Role sync finished", color, None, facts, 2);
        assert_eq!(ended(&last), [&entry], "{label}");
    }
}

#[test]
fn a_stopped_run_says_what_failed_and_how_many_members_it_did_not_reach() {
    let (mut core, now, _) = running(&["Steve", "Alex", "Bob", "Carl"]);
    core.handle(answer(7, RoleResult::Done, RoleResult::Refused), now);
    core.handle(panel_press("roles:stop", &[], "b2"), now);
    let last = core.handle(not_on_server(8), now);
    let facts = [
        ("Members checked", "2"),
        ("Not on the server", "Alex"),
        ("Refused by Discord", "<@&31> for <@7> (Steve)"),
        ("Not reached", "2"),
        ("What to do", "Change these roles by hand."),
    ];
    let entry = log_entry("🎭", "Role sync stopped", YELLOW, None, &facts, 2);
    assert_eq!(ended(&last), [&entry]);
}

// The newer run reaches the members whom the stopped one left.
#[test]
fn a_stopped_run_that_a_newer_one_replaces_leaves_out_whom_it_did_not_reach() {
    let (mut core, now, _) = running(&["Steve", "Alex", "Bob", "Carl"]);
    core.handle(answer(7, RoleResult::Done, RoleResult::Refused), now);
    core.handle(panel_press("roles:stop", &[], "b2"), now);
    let again = core.handle(panel_press("set:discord.join_roles", &["5"], "b3"), now);
    let facts = [
        ("Members checked", "1"),
        ("Refused by Discord", "<@&31> for <@7> (Steve)"),
        ("What to do", "Change these roles by hand."),
    ];
    let entry = log_entry("🎭", "Role sync stopped", YELLOW, None, &facts, 2);
    assert!(ended(&again).contains(&&entry), "{again:?}");
}

// Discord's IDs have up to 20 digits, and a name can have 16 underscores, which are escaped.
#[test]
fn the_list_of_refusals_ends_after_ten_members_and_counts_the_others() {
    let players: Vec<String> = (1..=12).map(|count| format!("Player{count}")).collect();
    let names: Vec<&str> = players.iter().map(String::as_str).collect();
    let (mut core, now, _) = running(&names);
    let mut last = Vec::new();
    for member in 7..19 {
        last = core.handle(answer(member, RoleResult::Done, RoleResult::Refused), now);
    }
    let mut refused: Vec<String> = (1..=10)
        .map(|count| format!("<@&31> for <@{}> (Player{count})", count + 6))
        .collect();
    refused.push("and 2 more".into());
    let facts = [
        ("Members checked", "12"),
        ("Refused by Discord", &refused.join("\n")),
        ("What to do", "Change these roles by hand."),
    ];
    let entry = log_entry("🎭", "Role sync finished", YELLOW, None, &facts, 2);
    assert_eq!(ended(&last), [&entry]);
}
