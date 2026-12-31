use super::invite_ranks::{linked_officer, listed_core, ranked_guild};
use super::invites::INVITED;
use super::join_requests::JOINED;
use super::member_list::read_list;
use super::members_page::{feed, list_of, listed, officer_opens};
use super::moderation::{officer_slash, press, submit};
use super::roles::{MEMBER, OFFICER, PLAIN, VERIFIED, sync, synced_settings};
use super::*;

// The seconds after `start` at which the member list was asked for, with one tick each second.
fn reads(core: &mut Core, start: Instant, seconds: std::ops::RangeInclusive<u64>) -> Vec<u64> {
    seconds
        .filter(|&second| {
            core.handle(Event::Tick, start + Duration::from_secs(second))
                .contains(&Action::SendInGame("g members".into()))
        })
        .collect()
}

// The officer's account, Alex, is an Officer, so the officer can kick a Member.
fn guild_with_members(row: &str) -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[MVP++] Notch ●  ", &[false]),
        line("                             -- Staff --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Officer --"),
        listed("Alex ●  ", &[true]),
        line("                             -- Member --"),
        listed(row, &[true, true]),
    ])
}

fn guild_with_steve() -> Vec<Event> {
    guild_with_members("[VIP] Steve ●  ")
}

// Hypixel lists Steve before any rank, so the list gives him none.
fn guild_with_steve_unranked() -> Vec<Event> {
    list_of(vec![
        listed("[VIP] Steve ●  ", &[true]),
        line("                             -- Guild Master --"),
        listed("[MVP++] Notch ●  ", &[false]),
        line("                             -- Staff --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Officer --"),
        listed("Alex ●  ", &[true]),
        line("                             -- Member --"),
        listed("Carl ●  ", &[false]),
    ])
}

// The officer runs /kick and confirms it.
fn kick(core: &mut Core, now: Instant) -> Vec<Action> {
    let kick = officer_slash("kick", &["Steve", "spam"], "t1");
    feed(
        core,
        vec![kick, press("confirm:600", "b1"), submit("Steve")],
        now,
    )
}

fn assert_rank_not_known(actions: &[Action]) {
    let shown = format!("{actions:?}");
    assert!(
        shown.contains("Steve's guild rank is not known yet."),
        "{shown}"
    );
}

#[test]
fn a_linked_new_member_gets_the_role_of_their_rank_after_one_read() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let now = read_list(&mut core, ranked_guild(), now);
    core.handle(Event::RoleJobDone, now);
    let joined = core.handle(line(JOINED), now);
    assert!(
        joined.contains(&sync(
            &[VERIFIED, MEMBER],
            &[OFFICER, PLAIN],
            "Steve is in the guild"
        )),
        "{joined:?}"
    );
    assert_eq!(reads(&mut core, now, 1..=11), [10]);
    let later = now + Duration::from_secs(12);
    let actions = feed(&mut core, guild_with_steve(), later);
    assert!(
        actions.contains(&sync(
            &[VERIFIED, MEMBER, PLAIN],
            &[OFFICER],
            "Steve is Member in the guild"
        )),
        "{actions:?}"
    );
    assert_eq!(reads(&mut core, now, 13..=200), [0; 0]);
}

#[test]
fn an_officer_can_kick_a_new_member_after_the_read_without_role_sync() {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(line(JOINED), now);
    let early = kick(&mut core, now);
    assert_rank_not_known(&early);
    assert_eq!(reads(&mut core, now, 1..=11), [10]);
    let later = now + Duration::from_secs(12);
    feed(&mut core, guild_with_steve(), later);
    let passed = kick(&mut core, later);
    assert!(
        passed.contains(&Action::SendInGame(format!("g kick {STEVE} spam"))),
        "{passed:?}"
    );
}

#[test]
fn two_joins_within_the_wait_share_one_read() {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(line(JOINED), now);
    assert_eq!(reads(&mut core, now, 1..=6), [0; 0]);
    core.handle(
        line("[VIP] Bob joined the guild!"),
        now + Duration::from_secs(6),
    );
    assert_eq!(reads(&mut core, now, 7..=11), [10]);
    let list = guild_with_members("[VIP] Steve ●  [VIP] Bob ●  ");
    feed(&mut core, list, now + Duration::from_secs(12));
    assert_eq!(reads(&mut core, now, 13..=200), [0; 0]);
}

#[test]
fn the_rank_of_an_invite_within_the_wait_saves_the_read() {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(officer_slash("invite", &["Steve", "veteran"], "t1"), now);
    sends_over_time(&mut core, vec![], now);
    core.handle(line(INVITED), now + Duration::from_secs(6));
    let joined = now + Duration::from_secs(60);
    let actions = core.handle(line(JOINED), joined);
    assert_eq!(
        sends_over_time(&mut core, actions, joined),
        [Action::SendInGame(format!("g setrank {STEVE} Veteran"))]
    );
    core.handle(
        line("[VIP] Steve was promoted from Member to Veteran"),
        joined + Duration::from_secs(6),
    );
    assert_eq!(reads(&mut core, joined, 7..=200), [0; 0]);
}

#[test]
fn a_new_member_who_leaves_within_the_wait_saves_the_read() {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(line(JOINED), now);
    core.handle(
        line("[VIP] Steve left the guild!"),
        now + Duration::from_secs(5),
    );
    assert_eq!(reads(&mut core, now, 6..=200), [0; 0]);
}

#[test]
fn a_failed_read_for_a_new_member_goes_again_after_a_minute() {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(line(JOINED), now);
    assert_eq!(reads(&mut core, now, 1..=11), [10]);
    let mut cut = guild_with_steve();
    cut.retain(|event| *event != listed("[VIP] Steve ●  ", &[true, true]));
    feed(&mut core, cut, now + Duration::from_secs(12));
    assert_eq!(reads(&mut core, now, 13..=73), [72]);
    feed(&mut core, guild_with_steve(), now + Duration::from_secs(74));
    assert_eq!(reads(&mut core, now, 75..=300), [0; 0]);
}

#[test]
fn a_list_that_shows_the_new_member_without_a_rank_starts_no_other_read() {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(line(JOINED), now);
    assert_eq!(reads(&mut core, now, 1..=11), [10]);
    let later = now + Duration::from_secs(12);
    feed(&mut core, guild_with_steve_unranked(), later);
    let refused = kick(&mut core, later);
    assert_rank_not_known(&refused);
    assert_eq!(reads(&mut core, now, 13..=300), [0; 0]);
}

// The Members page asks for the list, and Steve joins before its answer, which can miss him.
#[test]
fn a_read_from_before_the_join_does_not_count() {
    let (mut core, now) = listed_core(linked_officer());
    let now = now + Duration::from_secs(60);
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    core.handle(line(JOINED), now + Duration::from_secs(6));
    feed(&mut core, ranked_guild(), now + Duration::from_secs(7));
    assert_eq!(reads(&mut core, now, 8..=17), [16]);
}

// A read that another feature asks for after the join shows the new member too.
#[test]
fn a_read_after_the_join_for_another_reason_counts() {
    let (mut core, now) = listed_core(linked_officer());
    let now = now + Duration::from_secs(60);
    core.handle(line(JOINED), now);
    let opened = officer_opens(&mut core, now + Duration::from_secs(2));
    let sent = sends_over_time(&mut core, opened, now + Duration::from_secs(2));
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    feed(
        &mut core,
        guild_with_steve_unranked(),
        now + Duration::from_secs(8),
    );
    assert_eq!(reads(&mut core, now, 9..=200), [0; 0]);
}

// Mojang does not answer for Alexa, so the list holds the name as pending.
#[test]
fn a_new_member_whose_lookup_failed_gets_a_read_too() {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(line("[VIP] Alexa joined the guild!"), now);
    let failed = Event::Fetched(Fetched {
        fetch: Fetch::UuidOfName("alexa".into()),
        result: Err("operation timed out".into()),
    });
    core.handle(failed, now);
    assert_eq!(reads(&mut core, now, 1..=20), [10]);
}

// The Members page asks for the list, and Steve joins before its answer, which is cut.
#[test]
fn a_failed_read_from_before_the_join_does_not_delay_the_read() {
    let (mut core, now) = listed_core(linked_officer());
    let now = now + Duration::from_secs(60);
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    core.handle(line(JOINED), now + Duration::from_secs(6));
    let mut cut = guild_with_steve();
    cut.retain(|event| *event != listed("[VIP] Steve ●  ", &[true, true]));
    feed(&mut core, cut, now + Duration::from_secs(7));
    assert_eq!(reads(&mut core, now, 8..=70), [16]);
}

#[test]
fn the_wait_starts_at_the_join_and_not_at_the_answer_of_mojang() {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(line("[VIP] Alexa joined the guild!"), now);
    assert_eq!(reads(&mut core, now, 1..=6), [0; 0]);
    let named = super::player_links::mojang("Alexa");
    core.handle(named, now + Duration::from_secs(6));
    assert_eq!(reads(&mut core, now, 7..=20), [10]);
}

fn alexa_joins_without_a_uuid(core: &mut Core, now: Instant) {
    core.handle(line("[VIP] Alexa joined the guild!"), now);
    let failed = Event::Fetched(Fetched {
        fetch: Fetch::UuidOfName("alexa".into()),
        result: Err("operation timed out".into()),
    });
    core.handle(failed, now);
}

// Mojang answers for the name in the leave line with the player's new name, so the pending name
// never gets the UUID.
#[test]
fn a_pending_new_member_who_leaves_under_a_new_name_saves_the_read() {
    let (mut core, now) = listed_core(linked_officer());
    alexa_joins_without_a_uuid(&mut core, now);
    let left = now + Duration::from_secs(5);
    core.handle(line("[VIP] Alexa left the guild!"), left);
    let renamed = r#"{"id":"0123456789abcdef0123456789abcdef","name":"Alexandra"}"#;
    core.handle(fetched(Fetch::UuidOfName("alexa".into()), renamed), left);
    assert_eq!(reads(&mut core, now, 6..=200), [0; 0]);
}

// The read for Alexa went out after her join, so its list settles her, also when Steve joins
// before the answer. His rank then comes from a promotion.
#[test]
fn a_new_member_whom_their_read_does_not_list_gets_no_other_read() {
    let (mut core, now) = listed_core(linked_officer());
    alexa_joins_without_a_uuid(&mut core, now);
    assert_eq!(reads(&mut core, now, 1..=11), [10]);
    core.handle(line(JOINED), now + Duration::from_secs(11));
    feed(&mut core, ranked_guild(), now + Duration::from_secs(12));
    core.handle(
        line("[VIP] Steve was promoted from Member to Veteran"),
        now + Duration::from_secs(14),
    );
    assert_eq!(reads(&mut core, now, 15..=200), [0; 0]);
}

#[test]
fn a_list_from_before_the_join_of_a_pending_name_does_not_count() {
    let (mut core, now) = listed_core(linked_officer());
    let now = now + Duration::from_secs(60);
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    alexa_joins_without_a_uuid(&mut core, now + Duration::from_secs(6));
    feed(&mut core, ranked_guild(), now + Duration::from_secs(7));
    assert_eq!(reads(&mut core, now, 8..=17), [16]);
    feed(&mut core, ranked_guild(), now + Duration::from_secs(18));
    assert_eq!(reads(&mut core, now, 19..=200), [0; 0]);
}
