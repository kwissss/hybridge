use super::invites::prefix_invite;
use super::invites::{INVITED, named};
use super::join_requests::JOINED;
use super::member_list::read_list;
use super::members_page::{list_of, listed};
use super::moderation::{OFFICER, officer_slash};
use super::player_links::uuid_for;
use super::*;

// The bridge account is Staff, so it can give Officer, Veteran, Senior Member, and Member. The officer's
// account, Alex, is an Officer.
pub(super) fn ranked_guild() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[MVP++] Notch ●  ", &[false]),
        line(""),
        line("                             -- Staff --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(""),
        line("                             -- Officer --"),
        listed("Alex ●  ", &[true]),
        line(""),
        line("                             -- Veteran --"),
        listed("Bob ●  ", &[false]),
        line(""),
        line("                             -- Senior Member --"),
        listed("Dave ●  ", &[false]),
        line(""),
        line("                             -- Member --"),
        listed("Carl ●  ", &[false]),
    ])
}

// The officer is linked to Alex.
pub(super) fn linked_officer() -> Kept {
    let mut kept = named();
    kept.player_names.push(PlayerName {
        uuid: uuid_for("Alex"),
        name: "Alex".into(),
        at: wall(0),
    });
    kept.links = vec![Link {
        discord: OFFICER,
        uuid: uuid_for("Alex"),
    }];
    kept
}

// The core after the member list came, and a time after it.
pub(super) fn listed_core(kept: Kept) -> (Core, Instant) {
    let (mut core, now) = ready_core_with(kept);
    let later = read_list(&mut core, ranked_guild(), now);
    // The list's fifth unknown name goes to Mojang in the next window.
    core.handle(Event::Tick, later);
    (core, later)
}

fn steve_joins(core: &mut Core, now: Instant) -> Vec<Action> {
    let actions = core.handle(line(JOINED), now);
    sends_over_time(core, actions, now)
}

#[test]
fn the_rank_of_an_invite_is_given_once_when_the_player_joins() {
    let (mut core, now) = listed_core(linked_officer());
    let actions = core.handle(officer_slash("invite", &["Steve", "veteran"], "t1"), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame(format!("g invite {STEVE}"))]
    );
    core.handle(line(INVITED), now + Duration::from_secs(6));
    let joined = now + Duration::from_secs(60);
    assert_eq!(
        steve_joins(&mut core, joined),
        [Action::SendInGame(format!("g setrank {STEVE} Veteran"))]
    );
    let later = joined + Duration::from_secs(60);
    core.handle(line("[VIP] Steve left the guild!"), later);
    assert_eq!(steve_joins(&mut core, later), []);
}

#[test]
fn an_invites_rank_that_no_game_line_can_name_fails_at_once_and_sends_nothing() {
    let guild = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[MVP++] Notch ●  ", &[false]),
        line(""),
        line("                             -- Staff --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(""),
        line("                             -- Officer --"),
        listed("Alex ●  ", &[true]),
        line(""),
        line("                             -- Co-Leader --"),
        listed("Bob ●  ", &[false]),
        line(""),
        line("                             -- Member --"),
        listed("Carl ●  ", &[false]),
    ]);
    let (mut core, now) = ready_core_with(linked_officer());
    let now = read_list(&mut core, guild, now);
    core.handle(officer_slash("invite", &["Steve", "co-leader"], "t1"), now);
    sends_over_time(&mut core, vec![], now);
    core.handle(line(INVITED), now + Duration::from_secs(6));
    let joined = now + Duration::from_secs(60);
    let actions = core.handle(line(JOINED), joined);
    let failed = entry_at(
        "Set Rank",
        "That is not a valid rank name. Steve keeps the guild's default rank. Give Co-Leader with /setrank.",
        RED,
        Some(STEVE),
        &[
            ("Player", "Steve"),
            ("Invited by", "<@7>"),
            ("Rank", "Co-Leader"),
        ],
        73,
    );
    assert!(actions.contains(&failed), "{actions:?}");
    assert_eq!(sends_over_time(&mut core, actions, joined), []);
}

fn audits(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::Audit { .. }))
        .collect()
}

fn rank_audit(reply: &str, color: u32, at: u64) -> Action {
    let title = if color == GREEN {
        "Rank changed"
    } else {
        "Set Rank"
    };
    let facts = [
        ("Player", "Steve"),
        ("Invited by", "<@7>"),
        ("Rank", "Veteran"),
    ];
    entry_at(title, reply, color, Some(STEVE), &facts, at)
}

// An officer invited Steve with Veteran, Hypixel took the invite, and Steve joined.
fn invited_and_joined() -> (Core, Instant) {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(officer_slash("invite", &["Steve", "veteran"], "t1"), now);
    sends_over_time(&mut core, vec![], now);
    core.handle(line(INVITED), now + Duration::from_secs(6));
    let joined = now + Duration::from_secs(60);
    steve_joins(&mut core, joined);
    (core, joined + Duration::from_secs(1))
}

#[test]
fn the_audit_entry_and_the_join_card_name_the_rank() {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(officer_slash("invite", &["Steve", "veteran"], "t1"), now);
    sends_over_time(&mut core, vec![], now);
    let reply = "Invited Steve, who has 5m to accept.";
    assert_eq!(
        audits(core.handle(line(INVITED), now + Duration::from_secs(6))),
        [entry_at(
            "Player invited",
            reply,
            GREEN,
            Some(STEVE),
            &[("Player", "Steve"), ("By", "<@7>"), ("Rank", "Veteran")],
            19,
        )]
    );
    let joined = now + Duration::from_secs(60);
    let mut actions = core.handle(line(JOINED), joined);
    actions.extend(core.handle(Event::Tick, joined + Duration::from_secs(1)));
    let cards: Vec<&Card> = actions
        .iter()
        .filter_map(|action| match action {
            Action::PostCard { card, .. } => Some(card),
            _ => None,
        })
        .collect();
    assert_eq!(cards.len(), 1, "{actions:?}");
    assert_eq!(cards[0].sections[1], "Invited by <@7> as Veteran");
}

#[test]
fn the_answer_to_the_rank_after_the_join_is_audited() {
    let promoted = "[VIP] Steve was promoted from Member to Veteran";
    let refused = "Your guild rank does not have permission to use this!";
    let cases = [
        (
            "research: given",
            Some(promoted),
            rank_audit(promoted, GREEN, 74),
        ),
        (
            "refused",
            Some(refused),
            rank_audit(
                "Your guild rank does not have permission to use this! Steve keeps the guild's \
                 default rank. Give Veteran with /setrank.",
                RED,
                74,
            ),
        ),
        (
            "no answer",
            None,
            rank_audit(
                "Hypixel did not answer. Steve keeps the guild's default rank. Give Veteran with \
                 /setrank.",
                YELLOW,
                84,
            ),
        ),
    ];
    for (label, hypixel, audit) in cases {
        let (mut core, now) = invited_and_joined();
        let actions = match hypixel {
            Some(hypixel) => core.handle(line(hypixel), now),
            None => core.handle(Event::Tick, now + Duration::from_secs(10)),
        };
        assert_eq!(audits(actions), [audit], "{label}");
    }
}

#[test]
fn a_rank_with_the_prefix_takes_the_rest_of_the_message() {
    let (mut core, now) = listed_core(linked_officer());
    let mut event = prefix_invite("Steve", &[OFFICER_ROLE]);
    if let Event::DiscordMessage(message) = &mut event {
        message.content = "!invite Steve senior member".into();
    }
    let actions = core.handle(event, now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame(format!("g invite {STEVE}"))]
    );
    core.handle(line(INVITED), now + Duration::from_secs(6));
    assert_eq!(
        steve_joins(&mut core, now + Duration::from_secs(60)),
        [Action::SendInGame(format!(
            "g setrank {STEVE} Senior Member"
        ))]
    );
}

#[test]
fn an_invite_and_its_rank_are_kept_until_the_player_takes_it() {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(officer_slash("invite", &["Steve", "veteran"], "t1"), now);
    sends_over_time(&mut core, vec![], now);
    let invite = |left: u64| Invite {
        uuid: STEVE,
        officer: OFFICER,
        rank: Some("Veteran".into()),
        left: Duration::from_secs(left),
    };
    let taken = core.handle(line(INVITED), now + Duration::from_secs(6));
    assert!(
        taken.contains(&Action::Save(Part::Invites(vec![invite(300)]))),
        "{taken:?}"
    );
    let joined = core.handle(line(JOINED), now + Duration::from_secs(60));
    assert!(
        joined.contains(&Action::Save(Part::Invites(Vec::new()))),
        "{joined:?}"
    );
}

#[test]
fn an_invite_from_before_a_restart_gives_its_rank_and_names_the_officer() {
    let kept = Kept {
        invites: vec![Invite {
            uuid: STEVE,
            officer: OFFICER,
            rank: Some("Veteran".into()),
            left: Duration::from_secs(120),
        }],
        ..linked_officer()
    };
    let (mut core, now) = listed_core(kept);
    let mut actions = core.handle(line(JOINED), now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    let sections: Vec<Vec<String>> = actions
        .iter()
        .filter_map(|action| match action {
            Action::PostCard { card, .. } => Some(card.sections.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(sections.len(), 1, "{actions:?}");
    assert_eq!(sections[0][1], "Invited by <@7> as Veteran");
    assert_eq!(
        sends_over_time(&mut core, actions, now + Duration::from_secs(1)),
        [Action::SendInGame(format!("g setrank {STEVE} Veteran"))]
    );
}

#[test]
fn an_expired_invite_gives_no_rank_and_leaves_the_store() {
    let kept = Kept {
        invites: vec![Invite {
            uuid: STEVE,
            officer: OFFICER,
            rank: Some("Veteran".into()),
            left: Duration::from_secs(120),
        }],
        ..linked_officer()
    };
    let (mut core, now) = listed_core(kept);
    let joined = now + Duration::from_secs(300);
    let actions = core.handle(line(JOINED), joined);
    assert!(
        actions.contains(&Action::Save(Part::Invites(Vec::new()))),
        "{actions:?}"
    );
    assert_eq!(sends_over_time(&mut core, actions, joined), []);
}

const STEVIE_JOINED: &str = "[VIP] Stevie joined the guild!";

// Steve took the invite under a new name, which only Mojang can turn into his UUID.
fn mojang_stevie() -> Event {
    let body = format!(r#"{{"id":"{}","name":"Stevie"}}"#, STEVE);
    fetched(Fetch::UuidOfName("stevie".into()), &body)
}

// The "Invited by" line comes from the lookup, so it needs no list of head emojis: the rows are
// a listed app without emojis, no list yet, and a failed list.
#[test]
fn a_player_who_renamed_after_the_invite_gets_its_rank_and_the_officer_on_the_card() {
    for emojis in [Some(Some(Vec::new())), None, Some(None)] {
        renamed_player_joins(emojis.map(Event::HeadEmojis));
    }
}

fn renamed_player_joins(emojis: Option<Event>) {
    let (mut core, now) = listed_core(linked_officer());
    if let Some(emojis) = emojis {
        core.handle(emojis, now);
    }
    core.handle(officer_slash("invite", &["Steve", "veteran"], "t1"), now);
    sends_over_time(&mut core, vec![], now);
    core.handle(line(INVITED), now + Duration::from_secs(6));
    let joined = now + Duration::from_secs(60);
    let actions = core.handle(line(STEVIE_JOINED), joined);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("stevie".into()))),
        "{actions:?}"
    );
    let mut actions = core.handle(mojang_stevie(), joined);
    actions.extend(core.handle(Event::Tick, joined + Duration::from_secs(5)));
    let sections: Vec<Vec<String>> = actions
        .iter()
        .filter_map(|action| match action {
            Action::PostCard { card, .. } => Some(card.sections.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(sections.len(), 1, "{actions:?}");
    assert_eq!(sections[0][1], "Invited by <@7> as Veteran");
    assert_eq!(
        sends_over_time(&mut core, actions, joined + Duration::from_secs(5)),
        [
            Action::SendInGame(format!("g setrank {STEVE} Veteran")),
            Action::SendInGame("g members".into()),
        ]
    );
}

#[test]
fn a_join_whom_mojang_cannot_name_keeps_the_invite_and_gives_no_rank() {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(officer_slash("invite", &["Steve", "veteran"], "t1"), now);
    sends_over_time(&mut core, vec![], now);
    core.handle(line(INVITED), now + Duration::from_secs(6));
    let joined = now + Duration::from_secs(60);
    core.handle(line(STEVIE_JOINED), joined);
    let actions = core.handle(no_player("stevie"), joined);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Save(Part::Invites(_)))),
        "{actions:?}"
    );
    assert_eq!(sends_over_time(&mut core, actions, joined), []);
}
