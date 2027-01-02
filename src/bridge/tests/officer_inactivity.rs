// An officer sets the inactivity notice of another player with /inactivity.
use super::accounts::forcelink;
use super::head_emojis::{head, listed};
use super::inactivity::{confirmed, member_slash};
use super::moderation::{officer_slash, refused, refused_with, slash_interaction};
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

fn edited(card: Card) -> Action {
    Action::EditResponse {
        interaction: slash_interaction("t1"),
        card,
    }
}

fn posted(first: &str) -> Action {
    let facts = "**Until** · <t:1701209602:f>, <t:1701209602:R>\n**Reason** · exams";
    card_to(OFFICER_CHANNEL, sectioned(&[first, facts], YELLOW))
}

fn unlinked(player: &str) -> String {
    format!("{player} has no linked Discord account. Link it with /forcelink first.")
}

fn set() -> Card {
    confirmed(
        link(8, "Alex").uuid,
        &[
            "✅\u{2002}**Alex's inactivity notice is set.**\n\
             It ends on <t:1701209602:f>, <t:1701209602:R>.\n\
             **Reason** · exams",
            "-# If you want to remove it, run `/back Alex`.",
        ],
    )
}

const POST: &str = "**Steve** set an inactivity notice for **Alex**";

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
            edited(set()),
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
                response: Response::PrivateCard(set()),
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
            [refused_with(refused_card(
                "Only officers can set another player's notice."
            ))],
            "{player}"
        );
    }
}

#[test]
fn the_own_name_or_tag_sets_the_own_notice() {
    let own = [
        (officer_sets("steve"), 7, "Steve"),
        (officer_sets("<@7>"), 7, "Steve"),
        (
            member_slash("inactivity", &["2 weeks", "exams", "bob"]),
            9,
            "Bob",
        ),
        (
            member_slash("inactivity", &["2 weeks", "exams", "<@!9>"]),
            9,
            "Bob",
        ),
    ];
    for (event, member, name) in own {
        let (mut core, now) = ready_core_with(linked());
        let label = format!("{event:?}");
        let actions = core.handle(event, now);
        let shown = format!("{actions:?}");
        assert!(
            shown.contains("**Your inactivity notice is set.**"),
            "{label}: {shown}"
        );
        let away = format!("**{name}** will be inactive until <t:1701209602:f>, <t:1701209602:R>");
        let post = sectioned(&[&away, "**Reason** · exams"], YELLOW);
        assert!(
            actions.ends_with(&[
                saved(vec![notice(member, "exams")]),
                card_to(OFFICER_CHANNEL, post)
            ]),
            "{label}: {shown}"
        );
    }
}

#[test]
fn a_player_without_a_link_gets_no_notice() {
    let (mut core, now) = ready_core_with(linked());
    assert_eq!(
        core.handle(officer_sets("Carl"), now),
        [deferred(), edited(refused_card(&unlinked("Carl")))]
    );
    let (mut core, now) = ready_core_with(linked());
    assert_eq!(
        core.handle(officer_sets("<@10>"), now),
        [refused_with(refused_card(
            "<@10> has no linked Minecraft account. Link it with /forcelink first."
        ))]
    );
    let (mut core, now) = ready_core_with(linked());
    core.handle(officer_sets("notch"), now);
    assert_eq!(
        core.handle(no_player("notch"), now),
        [edited(refused_card("No player is named notch."))]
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
        actions.contains(&edited(refused_card(&unlinked("Dave")))),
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
            edited(refused_card(
                "The longest inactivity notice is 30d. Pick a shorter one."
            ))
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
                response: Response::PrivateCard(confirmed(
                    link(8, "Alex").uuid,
                    &["✅\u{2002}**Your inactivity notice ended.**\nWelcome back!"]
                )),
            },
            Action::Save(Part::InactivityGraces(vec![InactivityGrace {
                member: id(8),
                until: wall(2 + 3 * 86_400),
            }])),
            saved(vec![]),
            card_to(
                OFFICER_CHANNEL,
                sectioned(&["**Alex** ended their inactivity notice"], GREEN)
            ),
        ]
    );
}

#[test]
fn the_posts_show_the_head_of_each_player() {
    let (mut core, now) = ready_core_with(linked());
    let alex = link(8, "Alex").uuid;
    let steve = link(7, "Steve").uuid;
    core.handle(listed(&[(alex.as_str(), 78), (steve.as_str(), 77)]), now);
    let (steve, alex) = (head(steve, 77), head(alex, 78).replace('\u{2002}', " "));
    for (event, first) in [
        (
            officer_sets("<@8>"),
            format!("{steve}**Steve** set an inactivity notice for {alex}**Alex**"),
        ),
        (
            officer_slash("back", &["Alex"], "t1"),
            format!("{steve}**Steve** ended the inactivity notice of {alex}**Alex**"),
        ),
    ] {
        let actions = core.handle(event, now);
        let first_line = actions.iter().find_map(|action| match action {
            Action::PostCard { card, .. } => Some(card.sections[0].as_str()),
            _ => None,
        });
        assert_eq!(first_line, Some(first.as_str()), "{actions:?}");
    }
}

// Officer 7 has no link, so the posts show the name on Discord, which can hold Markdown.
#[test]
fn an_officer_without_a_link_has_the_display_name() {
    let (mut core, now) = ready_core_with(Kept {
        links: vec![link(8, "Alex")],
        ..linked()
    });
    let by = |mut event: Event| {
        if let Event::SlashCommand(slash) = &mut event {
            slash.author.display_name = "Ali_ce*".into();
        }
        event
    };
    for (event, first) in [
        (
            officer_sets("Alex"),
            "**Ali\\_ce\\*** set an inactivity notice for **Alex**",
        ),
        (
            officer_slash("back", &["Alex"], "t1"),
            "**Ali\\_ce\\*** ended the inactivity notice of **Alex**",
        ),
    ] {
        let actions = core.handle(by(event), now);
        let first_line = actions.iter().find_map(|action| match action {
            Action::PostCard { card, .. } => Some(card.sections[0].as_str()),
            _ => None,
        });
        assert_eq!(first_line, Some(first), "{actions:?}");
    }
}

#[test]
fn a_notice_from_an_officer_without_a_reason_shows_only_its_end() {
    let (mut core, now) = ready_core_with(linked());
    let set = officer_slash("inactivity", &["2 weeks", "", "<@8>"], "t1");
    let actions = core.handle(set, now);
    let facts = "**Until** · <t:1701209602:f>, <t:1701209602:R>";
    let post = card_to(OFFICER_CHANNEL, sectioned(&[POST, facts], YELLOW));
    assert_eq!(actions.last(), Some(&post));
}
