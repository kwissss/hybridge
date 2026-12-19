use super::auto_rank_runs::on;
use super::auto_ranks::rule;
use super::*;

const OUTSIDE_GUILD: &str = "You must be in a guild to use this command!";

// From research of Hypixel's join notification, not captured, with the bridge account as the
// player.
const JOINED: &str = "[VIP+] KRISTIAAAAAAAAAN joined the guild!";

// The bridge account's online line was refused, so the bridge knows it is in no guild. A rule
// asks for a SkyBlock level, which a new member's join would fetch.
fn outside_core() -> (Core, Instant) {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let (mut core, now) = ready_core_with(on(rules));
    core.handle(line(OUTSIDE_GUILD), now);
    (core, now)
}

#[test]
fn the_accounts_own_join_posts_no_join_card_keeps_no_join_date_and_fetches_no_level() {
    let (mut core, now) = outside_core();
    let actions = core.handle(line(JOINED), now);
    let unwanted: Vec<&Action> = actions
        .iter()
        .filter(|action| {
            matches!(
                action,
                Action::PostCard { .. } | Action::Post { .. } | Action::Save(_) | Action::Fetch(_)
            )
        })
        .collect();
    assert_eq!(unwanted, Vec::<&Action>::new());
}

// Ranks, the guild's name, and the roles come from the member list.
#[test]
fn the_accounts_own_join_reads_the_member_list_at_once() {
    let (mut core, now) = outside_core();
    let actions = core.handle(line(JOINED), now);
    assert!(
        sends_over_time(&mut core, actions, now).contains(&Action::SendInGame("g members".into()))
    );
}

// From research of Hypixel's guild invitation, not captured.
const INVITATION: &str = "-----------------------------------------------------\n[MVP++] Steve has invited you to join their guild, MyGuild!\nClick here to accept or type /guild accept Steve!\n-----------------------------------------------------";

// The member list goes ahead of the online line that waits after the accept, so the bridge
// knows the guild's name before the account speaks there.
#[test]
fn an_accepted_invitation_reads_the_member_list_before_the_online_line() {
    let (mut core, now) = ready_core();
    core.handle(line(OUTSIDE_GUILD), now);
    let invited = core.handle(line(INVITATION), now);
    assert_eq!(
        sends(invited),
        [Action::SendInGame("g accept Steve".into())]
    );
    let joined = core.handle(line(JOINED), now);
    assert_eq!(
        sends_over_time(&mut core, joined, now),
        [Action::SendInGame("g members".into()), online_line()]
    );
}

// Discord messages wait while the account cannot speak, so the online line goes at once
// instead of after the 5 minutes between speak checks.
#[test]
fn the_accounts_own_join_checks_at_once_that_it_can_speak() {
    let (mut core, now) = outside_core();
    let joined = core.handle(line(JOINED), now);
    assert_eq!(
        sends_over_time(&mut core, joined, now),
        [Action::SendInGame("g members".into()), online_line()]
    );
}
