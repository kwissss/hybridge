use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;

use twilight_http::Client;
use twilight_model::guild::Guild;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;
use twilight_model::oauth::ApplicationFlags;

use super::http::{Error, read_answer};
use super::members::{PAGE, application_flags, has_members_intent, list_members};
use super::role_sync::{calls, role_answer};
use crate::bridge::{MemberSync, NicknameResult, SyncOutcome};
use crate::telemetry;

// The linked members that one read of the Discord server's members found, for the role syncs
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

// What is kept when the application's flags rule out the list, which Discord would refuse without
// the Server Members intent. An install without the intent is a supported setup, so it logs
// nothing.
pub fn before_read(flags: Result<ApplicationFlags, Error>) -> Option<LinkedMembers> {
    match flags {
        Ok(flags) if has_members_intent(flags) => None,
        Ok(_) => Some(LinkedMembers::default()),
        Err(err) => {
            telemetry::warn_failed!(err, "cannot read the Discord application's flags");
            Some(LinkedMembers::default())
        }
    }
}

// In traces of a server with more than 100,000 members, a page of the list took about as long as
// this many reads of one member.
const READS_OF_A_PAGE: u64 = 5;

// Whether the list of a server with this many members takes no longer than one read for each linked
// member. Without the number of members, the list could have any length.
pub fn list_is_faster(on_server: Option<u64>, linked: usize) -> bool {
    let Some(on_server) = on_server else {
        return false;
    };
    // The last page is the first one that is not full, so a full page needs one more behind it.
    let pages = on_server / u64::from(PAGE) + 1;
    pages * READS_OF_A_PAGE <= linked as u64
}

// About how many members the server has, which Discord gives in one request.
async fn member_count(client: &Client, server: Id<GuildMarker>) -> Option<u64> {
    let request = client.guild(server).with_counts(true);
    let server: Result<Guild, Error> = read_answer(client, request).await;
    match server {
        Ok(server) => server.approximate_member_count,
        Err(err) => {
            telemetry::warn_failed!(err, "cannot count the Discord members for the role sync");
            None
        }
    }
}

impl LinkedMembers {
    // Discord lists every member, so this keeps only the ones that the syncs name.
    pub async fn read(client: &Client, server: Option<NonZeroU64>, members: &[NonZeroU64]) -> Self {
        // Each role sync fails without a server too, and says so.
        let Some(server) = server else {
            return Self::default();
        };
        if let Some(kept) = before_read(application_flags(client).await) {
            return kept;
        }
        if !list_is_faster(member_count(client, Id::from(server)).await, members.len()) {
            return Self::default();
        }
        let members: HashSet<NonZeroU64> = members.iter().copied().collect();
        let list = list_members(client, Id::from(server), |member| {
            let id = member.user.id.into_nonzero();
            members.contains(&id).then(|| {
                let member = LinkedMember {
                    roles: member.roles.into_iter().map(Id::into_nonzero).collect(),
                    nickname: member.nick,
                };
                (id, member)
            })
        });
        Self::from_list(server, list.await)
    }

    pub fn from_list(
        server: NonZeroU64,
        list: Result<Vec<(NonZeroU64, LinkedMember)>, Error>,
    ) -> Self {
        match list {
            Ok(found) => Self {
                server: Some(server),
                found: found.into_iter().collect(),
            },
            Err(err) => {
                telemetry::warn_failed!(err, "cannot list the Discord members for the role sync");
                Self::default()
            }
        }
    }

    // The answer to a role sync whose member is already as the sync wants. None when the sync must
    // read the member: a change never rests on this list, because it can be old by now. For the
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
