use super::invite_ranks::{linked_officer, listed_core, ranked_guild};
use super::member_list::read_list;
use super::members_page::{list_of, listed};
use super::moderation::{bold, refused_officer, slash_interaction};
use super::player_links::uuid_for;
use super::*;

// The guild's members besides Steve, whom the directory already knows.
fn named_members() -> Kept {
    let mut kept = linked_officer();
    for name in ["Notch", "Bob", "Dave", "Carl"] {
        kept.player_names.push(PlayerName {
            uuid: uuid_for(name),
            name: name.into(),
            at: wall(0),
        });
    }
    kept
}

pub(super) fn slash_as(name: &str, arguments: &[&str], roles: &[u64]) -> Event {
    Event::SlashCommand(SlashCommand {
        interaction: slash_interaction("t1"),
        name: name.into(),
        arguments: arguments.iter().map(|&argument| argument.into()).collect(),
        channel: OTHER_CHANNEL,
        user: super::moderation::OFFICER,
        author: user("Alice"),
        roles: roles
            .iter()
            .map(|&role| NonZeroU64::new(role).unwrap())
            .collect(),
        manager: false,
        server: Some(SERVER),
    })
}

// A command with its arguments and roles, and its game line or refusal.
type Case<'a> = (
    &'a str,
    &'a [&'a str],
    &'a [u64],
    Kept,
    Result<String, &'a str>,
);

const OFFICER_ONLY: &[u64] = &[OFFICER_ROLE];
const ADMIN: &[u64] = &[ADMIN_ROLE];

// The officer's account, Alex, is an Officer, so the officer changes members up to Veteran.
// The bridge account is Staff.
#[test]
fn every_command_that_gives_a_rank_keeps_to_the_officers_rank_limit() {
    let at_most = "You can give at most Veteran.";
    let above = "You can only change members at Veteran or below. Notch is Guild Master.";
    let account = "The bridge account can only give ranks below its own, Staff.";
    let no_rank = "You can't give ranks without a guild rank or a role with a rank ceiling.";
    let cases: [Case; 13] = [
        (
            "setrank",
            &["Bob", "senior member"],
            OFFICER_ONLY,
            named_members(),
            Ok(format!("g setrank {BOB} senior member")),
        ),
        (
            "setrank",
            &["Bob", "Officer"],
            OFFICER_ONLY,
            named_members(),
            Err(at_most),
        ),
        (
            "setrank",
            &["Notch", "Member"],
            OFFICER_ONLY,
            named_members(),
            Err(above),
        ),
        (
            "setrank",
            &["Bob", "Elder"],
            ADMIN,
            named_members(),
            Err("The guild has no rank named Elder."),
        ),
        (
            "setrank",
            &["Steve", "Member"],
            ADMIN,
            named_members(),
            Err("Steve is not in the guild."),
        ),
        (
            "promote",
            &["Dave"],
            OFFICER_ONLY,
            named_members(),
            Ok(format!("g promote {DAVE}")),
        ),
        (
            "promote",
            &["dave"],
            OFFICER_ONLY,
            named_members(),
            Ok(format!("g promote {DAVE}")),
        ),
        (
            "promote",
            &["Bob"],
            OFFICER_ONLY,
            named_members(),
            Err(at_most),
        ),
        ("promote", &["Alex"], ADMIN, named_members(), Err(account)),
        (
            "promote",
            &["Bob"],
            ADMIN,
            named_members(),
            Ok(format!("g promote {BOB}")),
        ),
        (
            "demote",
            &["Bob"],
            OFFICER_ONLY,
            named_members(),
            Ok(format!("g demote {BOB}")),
        ),
        (
            "demote",
            &["Notch"],
            OFFICER_ONLY,
            named_members(),
            Err(above),
        ),
        (
            "demote",
            &["Carl"],
            OFFICER_ONLY,
            Kept {
                links: Vec::new(),
                ..named_members()
            },
            Err(no_rank),
        ),
    ];
    for (name, arguments, roles, kept, expected) in cases {
        let (mut core, now) = listed_core(kept);
        let actions = core.handle(slash_as(name, arguments, roles), now);
        let label = format!("/{name} {}", arguments.join(" "));
        match expected {
            Ok(line) => assert_eq!(
                sends_over_time(&mut core, actions, now),
                [Action::SendInGame(line)],
                "{label}"
            ),
            Err(text) => {
                let shown = ["Notch", "Steve"]
                    .iter()
                    .fold(text.to_string(), |text, name| bold(&text, name));
                assert_eq!(actions[..1], [refused_officer(&shown)], "{label}");
                assert_eq!(
                    entry_refusals(&actions),
                    [(guild_title(name).to_string(), text.to_string())],
                    "{label}"
                );
            }
        }
    }
}

#[test]
fn a_bridge_account_at_the_lowest_rank_can_give_no_rank() {
    let (mut core, now) = ready_core_with(named_members());
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[MVP++] Notch ●  ", &[false]),
        line("                             -- Member --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  Carl ●  ", &[true, false]),
    ]);
    let later = read_list(&mut core, list, now);
    let text = "The bridge account can only give ranks below its own, Member.";
    for name in ["promote", "setrank"] {
        let actions = core.handle(slash_as(name, &["Carl", "Member"], ADMIN), later);
        assert_eq!(actions[..1], [refused_officer(text)], "/{name}");
    }
}

fn guild_title(name: &str) -> &'static str {
    match name {
        "setrank" => "Set Rank",
        "promote" => "Promote",
        "demote" => "Demote",
        _ => "Invite",
    }
}

fn deferred() -> Action {
    Action::Respond {
        interaction: slash_interaction("t1"),
        response: Response::Deferred { ephemeral: true },
    }
}

#[test]
fn a_rank_before_the_member_list_waits_for_the_list() {
    let cases: [(&str, &[&str], String); 2] = [
        ("invite", &["Steve", "Veteran"], format!("g invite {STEVE}")),
        ("promote", &["Dave"], format!("g promote {DAVE}")),
    ];
    for (name, arguments, line) in cases {
        let (mut core, now) = ready_core_with(named_members());
        let actions = core.handle(slash_as(name, arguments, OFFICER_ONLY), now);
        assert_eq!(actions, [deferred()], "{name}");
        let later = now + Duration::from_secs(1);
        let listed = feed_list(&mut core, later);
        assert_eq!(
            sends_over_time(&mut core, listed, later),
            [
                Action::SendInGame(line),
                Action::SendInGame("g mypermissions".into()),
                Action::SendInGame("g info".into())
            ],
            "{name}"
        );
    }
}

fn feed_list(core: &mut Core, now: Instant) -> Vec<Action> {
    ranked_guild()
        .into_iter()
        .flat_map(|event| core.handle(event, now))
        .collect()
}

#[test]
fn a_rank_waits_for_the_uuid_of_a_member_whom_the_directory_does_not_know() {
    let (mut core, now) = listed_core(linked_officer());
    // The member list asked Mojang for Dave already, so the rank waits for that answer.
    let actions = core.handle(slash_as("promote", &["Dave"], OFFICER_ONLY), now);
    assert_eq!(actions, [deferred()]);
    let found = format!(r#"{{"id":"{}","name":"Dave"}}"#, uuid_for("Dave"));
    let actions = core.handle(fetched(Fetch::UuidOfName("dave".into()), &found), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame(format!("g promote {DAVE}"))]
    );
}

// A kick, a mute, and a ban change no rank, but the officer acts only on members up to their
// rank limit, Veteran, and an officer without a limit acts on no member.
#[test]
fn a_kick_a_mute_and_a_ban_keep_to_the_officers_rank_limit() {
    let above = "You can only change members at Veteran or below. Notch is Guild Master.";
    let no_rank =
        "You can't kick, mute, or ban members without a guild rank or a role with a rank ceiling.";
    let unlinked = || Kept {
        links: Vec::new(),
        ..named_members()
    };
    let cases: [(&str, &[&str], Kept, &str, &str); 4] = [
        ("kick", &["Notch", "spam"], named_members(), "Kick", above),
        ("mute", &["Notch", "1h"], named_members(), "Mute", above),
        ("ban", &["Notch", "spam"], named_members(), "Ban", above),
        ("mute", &["Carl", "1h"], unlinked(), "Mute", no_rank),
    ];
    for (name, arguments, kept, title, text) in cases {
        let (mut core, now) = listed_core(kept);
        let actions = core.handle(slash_as(name, arguments, OFFICER_ONLY), now);
        let shown = bold(text, "Notch");
        assert_eq!(actions[..1], [refused_officer(&shown)], "/{name}");
        assert_eq!(
            entry_refusals(&actions),
            [(title.to_string(), text.to_string())],
            "/{name}"
        );
    }
}

// The ban of a player outside the guild acts on no member, so it needs no rank limit.
#[test]
fn an_officer_without_a_rank_limit_bans_a_player_outside_the_guild() {
    let (mut core, now) = listed_core(Kept {
        links: Vec::new(),
        ..named_members()
    });
    let actions = core.handle(slash_as("ban", &["Steve", "spam"], OFFICER_ONLY), now);
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::Save(Part::Bans(bans)) if bans.len() == 1)),
        "{actions:?}"
    );
}
