use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use serde_json::json;
use twilight_model::gateway::payload::incoming::MemberChunk;
use twilight_model::gateway::payload::outgoing::RequestGuildMembers;
use twilight_model::gateway::payload::outgoing::request_guild_members::RequestGuildMemberId;

use super::linked_members::{LinkedMembers, MemberRead, ReadEnd, member_requests};
use super::role_sync_tests::{ids, steve_sync};

fn server() -> NonZeroU64 {
    ids(&[800])[0]
}

fn linked(count: u64) -> Vec<NonZeroU64> {
    (1001..1001 + count).filter_map(NonZeroU64::new).collect()
}

fn ids_of(request: &RequestGuildMembers) -> Vec<u64> {
    let Some(RequestGuildMemberId::Multiple(ids)) = &request.d.user_ids else {
        panic!("a request names its members: {request:?}");
    };
    ids.iter().map(|id| id.get()).collect()
}

fn nonce(request: &RequestGuildMembers) -> String {
    (request.d.nonce.clone()).expect("each request has a nonce")
}

// The chunk of server 800 with this place and count in the answer to the nonce. Each member has the
// role and the nickname that `steve_sync` wants.
fn chunk(nonce: &str, place: (u32, u32), members: &[u64], not_found: &[u64]) -> MemberChunk {
    let members: Vec<_> = (members.iter())
        .map(|id| {
            json!({
                "user": {
                    "id": id.to_string(),
                    "username": format!("member{id}"),
                    "discriminator": "0",
                    "avatar": null,
                },
                "nick": "Steve",
                "roles": ["31"],
                "joined_at": "2026-12-01T10:00:00.000000+00:00",
                "deaf": false,
                "mute": false,
                "flags": 0,
            })
        })
        .collect();
    let not_found: Vec<_> = not_found.iter().map(u64::to_string).collect();
    let chunk = json!({
        "guild_id": "800",
        "members": members,
        "chunk_index": place.0,
        "chunk_count": place.1,
        "not_found": not_found,
        "nonce": nonce,
    });
    serde_json::from_value(chunk).unwrap()
}

fn started(members: &[NonZeroU64], now: Instant) -> (MemberRead, Vec<String>) {
    let requests = member_requests(server(), members, 5);
    let read = MemberRead::new(server(), members, &requests, now);
    (read, requests.iter().map(nonce).collect())
}

// Which of these members have an entry, so that a role sync that changes nothing needs no read.
fn with_entry(read: MemberRead, members: &[u64]) -> Vec<u64> {
    let mut found: LinkedMembers = read.into_members();
    (members.iter().copied())
        .filter(|&member| {
            let mut sync = steve_sync(800);
            sync.member = ids(&[member])[0];
            found.answer(&sync).is_some()
        })
        .collect()
}

#[test]
fn each_linked_member_is_in_exactly_one_request_of_at_most_100() {
    let cases = [
        (0, &[][..]),
        (1, &[1]),
        (100, &[100]),
        (101, &[100, 1]),
        (250, &[100, 100, 50]),
    ];
    for (count, sizes) in cases {
        let members = linked(count);
        let requests = member_requests(server(), &members, 5);
        let asked: Vec<Vec<u64>> = requests.iter().map(ids_of).collect();
        let lengths: Vec<usize> = asked.iter().map(Vec::len).collect();
        assert_eq!(lengths, sizes, "{count} members");
        let members: Vec<u64> = members.iter().map(|id| id.get()).collect();
        assert_eq!(asked.concat(), members, "{count} members");
        assert!(
            requests
                .iter()
                .all(|request| request.d.guild_id.get() == 800)
        );
        let nonces: Vec<String> = requests.iter().map(nonce).collect();
        assert_eq!(nonces, ["5", "6", "7"][..sizes.len()], "{count} members");
    }
}

#[test]
fn a_read_is_complete_after_the_last_chunk_of_its_request() {
    let now = Instant::now();
    let (mut read, nonces) = started(&linked(3), now);
    read.add(chunk(&nonces[0], (1, 2), &[1003], &[]));
    // The same chunk twice is no second chunk.
    read.add(chunk(&nonces[0], (1, 2), &[1003], &[]));
    assert_eq!(read.end(now), None);
    read.add(chunk(&nonces[0], (0, 2), &[1001, 1002], &[]));
    assert_eq!(read.end(now), Some(ReadEnd::Complete));
    assert_eq!(with_entry(read, &[1001, 1002, 1003]), [1001, 1002, 1003]);
}

#[test]
fn the_chunks_of_two_requests_can_come_mixed() {
    let now = Instant::now();
    let (mut read, nonces) = started(&linked(101), now);
    read.add(chunk(&nonces[0], (0, 2), &[1001], &[]));
    read.add(chunk(&nonces[1], (0, 1), &[1101], &[]));
    assert_eq!(read.end(now), None);
    read.add(chunk(&nonces[0], (1, 2), &[1002], &[]));
    assert_eq!(read.end(now), Some(ReadEnd::Complete));
    assert_eq!(with_entry(read, &[1001, 1002, 1101]), [1001, 1002, 1101]);
}

#[test]
fn a_member_who_is_not_in_the_answer_has_no_entry() {
    let now = Instant::now();
    let cases = [("in not_found", &[1002][..]), ("nowhere", &[])];
    for (case, not_found) in cases {
        let (mut read, nonces) = started(&linked(2), now);
        read.add(chunk(&nonces[0], (0, 1), &[1001], not_found));
        assert_eq!(read.end(now), Some(ReadEnd::Complete), "{case}");
        assert_eq!(with_entry(read, &[1001, 1002]), [1001], "{case}");
    }
}

#[test]
fn a_chunk_with_an_unknown_nonce_counts_for_nothing() {
    let now = Instant::now();
    let (mut read, nonces) = started(&linked(2), now);
    read.add(chunk("4", (0, 1), &[1001], &[]));
    let mut without = chunk(&nonces[0], (0, 1), &[1001], &[]);
    without.nonce = None;
    read.add(without);
    assert_eq!(read.end(now), None);
    read.add(chunk(&nonces[0], (0, 1), &[1002], &[]));
    assert_eq!(read.end(now), Some(ReadEnd::Complete));
    assert_eq!(with_entry(read, &[1001, 1002]), [1002]);
}

#[test]
fn a_read_ends_after_10_seconds_with_the_members_that_came() {
    let now = Instant::now();
    let (mut read, nonces) = started(&linked(150), now);
    let not_found: Vec<u64> = (1103..=1150).collect();
    read.add(chunk(&nonces[1], (0, 1), &[1101, 1102], &not_found));
    let late = now + Duration::from_secs(10);
    assert_eq!(read.deadline(), late);
    assert_eq!(read.end(late - Duration::from_millis(1)), None);
    assert_eq!(read.end(late), Some(ReadEnd::Early { unread: 100 }));
    assert_eq!(with_entry(read, &[1001, 1101, 1102, 1103]), [1101, 1102]);
}

#[test]
fn a_late_answer_of_which_a_part_came_counts_the_members_it_did_not_name() {
    let now = Instant::now();
    let (mut read, nonces) = started(&linked(5), now);
    read.add(chunk(&nonces[0], (0, 2), &[1001, 1002], &[1003]));
    let end = read.end(now + Duration::from_secs(10));
    assert_eq!(end, Some(ReadEnd::Early { unread: 2 }));
}

#[test]
fn a_read_without_the_gateway_ends_at_once() {
    let now = Instant::now();
    let (mut never, _) = started(&linked(101), now);
    never.gateway_gone();
    assert_eq!(never.end(now), Some(ReadEnd::Early { unread: 101 }));
    assert_eq!(with_entry(never, &[1001]), [0; 0]);

    let (mut lost, nonces) = started(&linked(101), now);
    lost.add(chunk(&nonces[1], (0, 1), &[1101], &[]));
    lost.gateway_gone();
    assert_eq!(lost.end(now), Some(ReadEnd::Early { unread: 100 }));
    assert_eq!(with_entry(lost, &[1001, 1101]), [1101]);
}
