use super::auto_links::uuid_for;
use super::invites::prefix_invite;
use super::invites::{INVITED, named};
use super::join_requests::JOINED;
use super::member_list::read_list;
use super::members_page::{list_of, listed};
use super::moderation::{OFFICER, officer_slash, refused, slash_interaction};
use super::*;

// The bridge account is Staff, so it can give Officer, Veteran, Senior Member, and Member. The officer's
// account, Alex, is an Officer.
pub(super) fn ranked_guild() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[MVP++] Notch ●  ", &[false]),
        line(""),
        line("                             -- Staff --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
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
        [Action::SendInGame("g invite Steve".into())]
    );
    core.handle(line(INVITED), now + Duration::from_secs(6));
    let joined = now + Duration::from_secs(60);
    assert_eq!(
        steve_joins(&mut core, joined),
        [Action::SendInGame("g setrank Steve Veteran".into())]
    );
    let later = joined + Duration::from_secs(60);
    core.handle(line("[VIP] Steve left the guild!"), later);
    assert_eq!(steve_joins(&mut core, later), []);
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

const MEMBER_CEILING: u64 = 31;
const VETERAN_CEILING: u64 = 32;
const OFFICER_CEILING: u64 = 33;

fn ceilings() -> Vec<RolePermissions> {
    [
        (MEMBER_CEILING, "Member"),
        (VETERAN_CEILING, "Veteran"),
        (OFFICER_CEILING, "Officer"),
    ]
    .into_iter()
    .map(|(role, rank)| RolePermissions {
        role: NonZeroU64::new(role).unwrap(),
        commands: Vec::new(),
        rank_ceiling: Some(rank.into()),
    })
    .collect()
}

fn invite_as(roles: &[u64], rank: &str) -> Event {
    let arguments = ["Steve", rank].iter().map(|&text| text.into()).collect();
    Event::SlashCommand(SlashCommand {
        interaction: slash_interaction("t1"),
        name: "invite".into(),
        arguments,
        channel: OTHER_CHANNEL,
        user: OFFICER,
        author: user("Alice"),
        roles: roles
            .iter()
            .map(|&role| NonZeroU64::new(role).unwrap())
            .collect(),
    })
}

#[test]
fn an_officer_gives_ranks_up_to_the_higher_of_their_guild_rank_and_rank_ceiling() {
    let unlinked = || Kept {
        role_permissions: ceilings(),
        ..named()
    };
    let linked = || Kept {
        role_permissions: ceilings(),
        ..linked_officer()
    };
    let no_rank = "You can't give ranks without a guild rank or a role with a rank ceiling.";
    let below_veteran = "You can give at most Veteran.";
    let cases = [
        (
            "guild rank Officer",
            linked(),
            &[OFFICER_ROLE][..],
            "Veteran",
            None,
        ),
        (
            "guild rank Officer",
            linked(),
            &[OFFICER_ROLE],
            "Officer",
            Some(below_veteran),
        ),
        (
            "neither",
            unlinked(),
            &[OFFICER_ROLE],
            "Member",
            Some(no_rank),
        ),
        (
            "neither, default rank",
            unlinked(),
            &[OFFICER_ROLE],
            "",
            None,
        ),
        (
            "ceiling Officer",
            unlinked(),
            &[OFFICER_ROLE, OFFICER_CEILING],
            "Officer",
            None,
        ),
        (
            "guild rank above ceiling",
            linked(),
            &[OFFICER_ROLE, MEMBER_CEILING],
            "Veteran",
            None,
        ),
        (
            "guild rank above ceiling",
            linked(),
            &[OFFICER_ROLE, MEMBER_CEILING],
            "Officer",
            Some(below_veteran),
        ),
        (
            "two ceilings",
            unlinked(),
            &[OFFICER_ROLE, MEMBER_CEILING, VETERAN_CEILING],
            "Veteran",
            None,
        ),
        (
            "two ceilings in the other order",
            unlinked(),
            &[OFFICER_ROLE, VETERAN_CEILING, MEMBER_CEILING],
            "Officer",
            Some(below_veteran),
        ),
        (
            "two ceilings",
            unlinked(),
            &[OFFICER_ROLE, MEMBER_CEILING, VETERAN_CEILING],
            "Officer",
            Some(below_veteran),
        ),
        ("admin", unlinked(), &[ADMIN_ROLE], "Officer", None),
        (
            "the bridge account's own rank",
            unlinked(),
            &[ADMIN_ROLE],
            "Staff",
            Some("The bridge account can only give ranks below its own, Staff."),
        ),
        (
            "unknown rank",
            unlinked(),
            &[ADMIN_ROLE],
            "Elder",
            Some("The guild has no rank named Elder."),
        ),
    ];
    for (label, kept, roles, rank, refusal) in cases {
        let (mut core, now) = listed_core(kept);
        let actions = core.handle(invite_as(roles, rank), now);
        match refusal {
            None => assert_eq!(
                sends_over_time(&mut core, actions, now),
                [Action::SendInGame("g invite Steve".into())],
                "{label}: {rank}"
            ),
            Some(text) => assert_eq!(
                actions,
                [
                    refused("Invite", text),
                    entry_at(
                        "Invite",
                        text,
                        RED,
                        Some(STEVE),
                        &[("Player", "Steve"), ("By", "<@7>")],
                        13,
                    ),
                ],
                "{label}: {rank}"
            ),
        }
    }
}

fn rank_suggestions(core: &mut Core, typed: &str, now: Instant) -> Vec<Action> {
    let event = Event::Autocomplete(Autocomplete {
        interaction: interaction("a1"),
        command: "invite".into(),
        option: "rank".into(),
        typed: typed.into(),
    });
    core.handle(event, now)
}

fn suggested(ranks: &[&str]) -> Vec<Action> {
    vec![Action::Respond {
        interaction: interaction("a1"),
        response: Response::Suggestions(ranks.iter().map(|&rank| rank.into()).collect()),
    }]
}

#[test]
fn the_rank_option_suggests_the_ranks_below_the_bridge_account() {
    let (mut core, now) = ready_core_with(named());
    let actions = rank_suggestions(&mut core, "", now);
    assert_eq!(without_sends(actions), suggested(&[]));
    let (mut core, now) = listed_core(named());
    assert_eq!(
        rank_suggestions(&mut core, "", now),
        suggested(&["Officer", "Veteran", "Senior Member", "Member"])
    );
    assert_eq!(
        rank_suggestions(&mut core, "MEMB", now),
        suggested(&["Senior Member", "Member"])
    );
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
        [Action::SendInGame("g invite Steve".into())]
    );
    core.handle(line(INVITED), now + Duration::from_secs(6));
    assert_eq!(
        steve_joins(&mut core, now + Duration::from_secs(60)),
        [Action::SendInGame("g setrank Steve Senior Member".into())]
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
        [Action::SendInGame("g setrank Steve Veteran".into())]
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
        [Action::SendInGame("g setrank Stevie Veteran".into())]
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

// The login gives the bridge account's UUID, so its rank needs no answer of the directory.
#[test]
fn the_bridge_account_rank_comes_from_the_uuid_of_its_login() {
    let (mut core, now) = listed_core(Kept::default());
    assert_eq!(
        rank_suggestions(&mut core, "", now),
        suggested(&["Officer", "Veteran", "Senior Member", "Member"])
    );
}
