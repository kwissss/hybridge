use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use twilight_model::gateway::payload::incoming::MemberChunk;
use twilight_model::gateway::payload::outgoing::RequestGuildMembers;
use twilight_model::id::Id;
use twilight_model::id::marker::UserMarker;

use super::role_sync::{calls, role_answer};
use crate::bridge::{MemberSync, NicknameResult, SyncOutcome};

// The linked members that one read over the gateway found, for the role syncs
// behind it. Without an entry here, a role sync reads its member itself.
#[derive(Default)]
pub struct LinkedMembers {
    server: Option<NonZeroU64>,
    found: HashMap<NonZeroU64, LinkedMember>,
}

pub struct LinkedMember {
    pub roles: Vec<NonZeroU64>,
    pub nickname: Option<String>,
}

impl LinkedMembers {
    pub fn new(server: NonZeroU64, found: HashMap<NonZeroU64, LinkedMember>) -> Self {
        Self {
            server: Some(server),
            found,
        }
    }

    // The answer to a role sync whose member is already as the sync wants. None when the sync must
    // read the member: a change never rests on this read, because it can be old by now. For the
    // same reason, each entry serves only one sync.
    pub fn answer(&mut self, sync: &MemberSync) -> Option<SyncOutcome> {
        if self.server != sync.server {
            return None;
        }
        let member = self.found.remove(&sync.member)?;
        let calls = calls(sync, &member.roles, member.nickname.as_deref());
        if calls.change_anything() {
            return None;
        }
        let nickname = if calls.name_kept {
            NicknameResult::Kept
        } else {
            NicknameResult::Done
        };
        Some(role_answer(&sync.add, &sync.remove, &[], nickname))
    }
}

// Discord drops the IDs of a request past this many without an error.
const IDS_IN_A_REQUEST: usize = 100;

// The requests that ask the gateway for exactly these members. Discord ignores a nonce of more than
// 32 bytes, which a number never has.
pub fn member_requests(
    server: NonZeroU64,
    members: &[NonZeroU64],
    first_nonce: u64,
) -> Vec<RequestGuildMembers> {
    let server = Id::from(server);
    (members.chunks(IDS_IN_A_REQUEST).zip(first_nonce..))
        .map(|(members, nonce)| {
            let members: Vec<Id<UserMarker>> = members.iter().copied().map(Id::from).collect();
            RequestGuildMembers::builder(server)
                .nonce(nonce.to_string())
                .user_ids(members)
                .expect("a request names at most 100 members")
        })
        .collect()
}

// How long a read waits for all its chunks. Discord answers within a second, and the other role
// jobs wait behind the read.
const READ_TIME: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq)]
pub enum ReadEnd {
    Complete,
    // The gateway was gone or the time was over, with this many members neither read nor named as
    // missing from the server.
    Early { unread: usize },
}

// Collects the chunks that answer the requests of one read.
pub struct MemberRead {
    server: NonZeroU64,
    // The requests without their whole answer, by nonce, with the chunks that came.
    open: HashMap<String, HashSet<u32>>,
    // The members whom no chunk has named yet.
    unread: HashSet<NonZeroU64>,
    found: HashMap<NonZeroU64, LinkedMember>,
    deadline: Instant,
    gateway_gone: bool,
}

impl MemberRead {
    pub fn new(
        server: NonZeroU64,
        members: &[NonZeroU64],
        requests: &[RequestGuildMembers],
        now: Instant,
    ) -> Self {
        let nonces = requests
            .iter()
            .filter_map(|request| request.d.nonce.clone());
        Self {
            server,
            open: nonces.map(|nonce| (nonce, HashSet::new())).collect(),
            unread: members.iter().copied().collect(),
            found: HashMap::new(),
            deadline: now + READ_TIME,
            gateway_gone: false,
        }
    }

    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    pub fn add(&mut self, chunk: MemberChunk) {
        let Some(nonce) = chunk.nonce else {
            return;
        };
        let Some(came) = self.open.get_mut(&nonce) else {
            return;
        };
        came.insert(chunk.chunk_index);
        if came.len() >= chunk.chunk_count as usize {
            self.open.remove(&nonce);
        }
        for id in chunk.not_found {
            self.unread.remove(&id.into_nonzero());
        }
        for member in chunk.members {
            let id = member.user.id.into_nonzero();
            self.unread.remove(&id);
            let member = LinkedMember {
                roles: member.roles.into_iter().map(Id::into_nonzero).collect(),
                nickname: member.nick,
            };
            self.found.insert(id, member);
        }
    }

    // No answer comes any more, also to a request that found no gateway.
    pub fn gateway_gone(&mut self) {
        self.gateway_gone = true;
    }

    pub fn end(&self, now: Instant) -> Option<ReadEnd> {
        if self.open.is_empty() {
            return Some(ReadEnd::Complete);
        }
        (self.gateway_gone || now >= self.deadline).then_some(ReadEnd::Early {
            unread: self.unread.len(),
        })
    }

    pub fn into_members(self) -> LinkedMembers {
        LinkedMembers::new(self.server, self.found)
    }
}
