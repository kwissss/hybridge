// An officer sets the inactivity notice of another player with /inactivity.
use super::accounts::forcelink;
use super::inactivity::member_slash;
use super::moderation::{officer_slash, refused, slash_interaction};
use super::player_links::{directory_knows, id, link, mojang};
use super::*;

const TITLE: &str = "Inactivity notice";
const TWO_WEEKS: u64 = 14 * 86_400;

// Officer 7 is Alice in Discord and Steve in the game. Member 8 is Alex, member 9 is Bob, member 10
// and Carl have no link.
fn linked() -> Kept {
    Kept {
        links: vec![link(7, "Steve"), link(8, "Alex"), link(9, "Bob")],
        player_names: directory_knows(&["Steve", "Alex", "Bob", "Carl"]),
        ..Kept::default()
    }
}

fn officer_sets(player: &str) -> Event {
    officer_slash("inactivity", &["2 weeks", "exams", player], "t1")
}

fn notice(member: u64, reason: &str) -> InactivityNotice {
    InactivityNotice {
        member: id(member),
        reason: reason.into(),
        until: wall(2 + TWO_WEEKS),
    }
}

fn deferred() -> Action {
    Action::Respond {
        interaction: slash_interaction("t1"),
        response: Response::Deferred { ephemeral: true },
    }
}

fn edited(text: &str, color: u32) -> Action {
    Action::EditResponse {
        interaction: slash_interaction("t1"),
        card: answer(TITLE, text, color),
    }
}

fn posted(title: &str) -> Action {
    let mut card = notification(title, YELLOW);
    let fields = [("Until", "<t:1701209602:f>"), ("Reason", "exams")];
    card.sections.push(facts_section(&fields));
    card_to(OFFICER_CHANNEL, card)
}

fn unlinked(player: &str) -> String {
    format!("{player} has no linked Discord account. Link it with /forcelink first.")
}

const SET: &str = "Set the inactivity notice of Alex for 14d, until <t:1701209602:f>.";
const POST: &str = "Alice set an inactivity notice for Alex";

fn saved(notices: Vec<InactivityNotice>) -> Action {
    Action::Save(Part::InactivityNotices(notices))
}

#[test]
fn an_officer_sets_a_notice_by_name_and_by_tag() {
    let (mut core, now) = ready_core_with(linked());
    assert_eq!(
        core.handle(officer_sets("alex"), now),
        [
            deferred(),
            edited(SET, GREEN),
            saved(vec![notice(8, "exams")]),
            posted(POST),
        ]
    );
    let (mut core, now) = ready_core_with(linked());
    assert_eq!(
        core.handle(officer_sets("<@8>"), now),
        [
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::PrivateCard(answer(TITLE, SET, GREEN)),
            },
            saved(vec![notice(8, "exams")]),
            posted(POST),
        ]
    );
}

#[test]
fn an_officer_sets_notices_for_players_in_a_row() {
    let (mut core, now) = ready_core_with(linked());
    let wait = refused(
        TITLE,
        "Wait a few seconds before you use /inactivity again.",
    );
    for player in ["Carl", "Alex", "<@9>"] {
        let actions = core.handle(officer_sets(player), now);
        assert!(!actions.contains(&wait), "{player}: {actions:?}");
    }
}

// The answer is the same for a player with and without a link, so it tells nobody who has one.
#[test]
fn a_member_who_names_somebody_else_is_refused() {
    for player in ["Alex", "<@8>", "Carl", "<@10>", "Dave"] {
        let (mut core, now) = ready_core_with(linked());
        assert_eq!(
            core.handle(
                member_slash("inactivity", &["2 weeks", "exams", player]),
                now
            ),
            [refused(
                TITLE,
                "Only officers can set another player's notice."
            )],
            "{player}"
        );
    }
}

#[test]
fn the_own_name_or_tag_sets_the_own_notice() {
    let own = [
        (officer_sets("steve"), 7, "Steve is away"),
        (officer_sets("<@7>"), 7, "Steve is away"),
        (
            member_slash("inactivity", &["2 weeks", "exams", "bob"]),
            9,
            "Bob is away",
        ),
        (
            member_slash("inactivity", &["2 weeks", "exams", "<@!9>"]),
            9,
            "Bob is away",
        ),
    ];
    for (event, member, title) in own {
        let (mut core, now) = ready_core_with(linked());
        let label = format!("{event:?}");
        let actions = core.handle(event, now);
        let shown = format!("{actions:?}");
        assert!(
            shown.contains("Inactivity notice set for 14d, until <t:1701209602:f>."),
            "{label}: {shown}"
        );
        assert!(
            actions.ends_with(&[saved(vec![notice(member, "exams")]), posted(title)]),
            "{label}: {shown}"
        );
    }
}

#[test]
fn a_player_without_a_link_gets_no_notice() {
    let (mut core, now) = ready_core_with(linked());
    assert_eq!(
        core.handle(officer_sets("Carl"), now),
        [deferred(), edited(&unlinked("Carl"), RED)]
    );
    let (mut core, now) = ready_core_with(linked());
    assert_eq!(
        core.handle(officer_sets("<@10>"), now),
        [refused(
            TITLE,
            "<@10> has no linked Minecraft account. Link it with /forcelink first."
        )]
    );
    let (mut core, now) = ready_core_with(linked());
    core.handle(officer_sets("notch"), now);
    assert_eq!(
        core.handle(no_player("notch"), now),
        [edited("No player is named notch.", RED)]
    );
}

#[test]
fn a_name_that_the_directory_does_not_know_waits_for_mojang() {
    let (mut core, now) = ready_core_with(linked());
    assert_eq!(
        core.handle(officer_sets("Dave"), now),
        [deferred(), Action::Fetch(Fetch::UuidOfName("dave".into()))]
    );
    let actions = core.handle(mojang("Dave"), now);
    assert!(
        actions.contains(&edited(&unlinked("Dave"), RED)),
        "{actions:?}"
    );
}

// An admin links Dave while both commands wait for his UUID.
#[test]
fn a_link_that_is_made_during_the_lookup_counts() {
    let (mut core, now) = ready_core_with(linked());
    core.handle(officer_sets("Dave"), now);
    core.handle(forcelink(3, &[ADMIN_ROLE], "10", "Dave"), now);
    let actions = core.handle(mojang("Dave"), now);
    assert!(
        actions.contains(&saved(vec![notice(10, "exams")])),
        "{actions:?}"
    );
}

#[test]
fn the_longest_time_counts_for_officers_too() {
    let (mut core, now) = ready_core_with(linked());
    let too_long = officer_slash("inactivity", &["31d", "", "Alex"], "t1");
    assert_eq!(
        core.handle(too_long, now),
        [
            deferred(),
            edited(
                "The longest inactivity notice is 30d. Pick a shorter one.",
                RED
            )
        ]
    );
}

#[test]
fn an_officers_notice_replaces_the_notice_and_the_grace_of_the_member() {
    let old = InactivityNotice {
        until: wall(100),
        ..notice(8, "vacation")
    };
    let (mut core, now) = ready_core_with(Kept {
        inactivity_notices: vec![old],
        ..linked()
    });
    let actions = core.handle(officer_sets("Alex"), now);
    assert!(
        actions.contains(&saved(vec![notice(8, "exams")])),
        "{actions:?}"
    );
    let grace = InactivityGrace {
        member: id(8),
        until: wall(100),
    };
    let (mut core, now) = ready_core_with(Kept {
        inactivity_graces: vec![grace],
        ..linked()
    });
    let actions = core.handle(officer_sets("Alex"), now);
    assert!(
        actions.contains(&Action::Save(Part::InactivityGraces(vec![]))),
        "{actions:?}"
    );
}

#[test]
fn the_member_ends_the_notice_of_an_officer_with_the_same_days_of_grace() {
    let (mut core, now) = ready_core_with(linked());
    core.handle(officer_sets("Alex"), now);
    let mut back = member_slash("back", &[""]);
    if let Event::SlashCommand(slash) = &mut back {
        slash.user = id(8);
    }
    assert_eq!(
        core.handle(back, now),
        [
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::PrivateCard(answer(
                    "Back",
                    "Your inactivity notice ended.",
                    GREEN
                )),
            },
            Action::Save(Part::InactivityGraces(vec![InactivityGrace {
                member: id(8),
                until: wall(2 + 3 * 86_400),
            }])),
            saved(vec![]),
            card_to(OFFICER_CHANNEL, notification("Alex is back", GREEN)),
        ]
    );
}
