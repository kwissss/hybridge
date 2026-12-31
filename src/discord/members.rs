use std::num::NonZeroU64;
use std::sync::Arc;

use twilight_http::Client;
use twilight_model::guild::{Guild, Member};
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;
use twilight_model::oauth::{Application, ApplicationFlags};

use super::avatar;
use super::http::{Error, read_answer, read_list};
use super::role_sync::known_server;
use crate::bridge::{MemberSearch, NameSearch, ServerMember, ServerMemberRead};
use crate::telemetry;

// Discord's search matches the start of usernames and nicknames, so a short name can match
// many members before the exact one.
const SEARCH_LIMIT: u16 = 1000;

// Discord's largest page of server members.
pub(super) const PAGE: u16 = 1000;

// In traces of a server with more than 100,000 members, a page of the list took about 2 seconds,
// so a list of this many takes about 20 seconds.
const MOST_LISTED: u64 = 10_000;

// Finds Discord members by username and lists them, both for Link members.
pub struct MemberFinder {
    client: Arc<Client>,
}

impl MemberFinder {
    pub fn new(client: Arc<Client>) -> Self {
        Self { client }
    }

    pub async fn find(&self, server: Option<NonZeroU64>, username: &str) -> MemberSearch {
        match self.search(server, username).await {
            NameSearch::Members(members) => (members.into_iter())
                .find(|member| member.username.eq_ignore_ascii_case(username))
                .map_or(MemberSearch::NoMember, MemberSearch::Member),
            NameSearch::Failed => MemberSearch::Failed,
        }
    }

    // The members whom Discord finds for this name, without the bots.
    pub async fn search(&self, server: Option<NonZeroU64>, name: &str) -> NameSearch {
        let members = async {
            let server = known_server(server)?;
            read_list(
                &self.client,
                self.client
                    .search_guild_members(server, name)
                    .limit(SEARCH_LIMIT),
            )
            .await
        }
        .await;
        match members {
            Ok(members) => NameSearch::Members(
                (members.into_iter())
                    .filter(|member| !member.user.bot)
                    .map(server_member)
                    .collect(),
            ),
            Err(err) => {
                telemetry::warn_failed!(err, "cannot search the Discord members");
                NameSearch::Failed
            }
        }
    }

    // Reads the flags each time, so that an intent turned on while the bridge runs counts. On
    // 2026-12-22, a bot with the intent had GATEWAY_GUILD_MEMBERS_LIMITED, and a bot without it
    // had neither flag.
    pub async fn read_all(&self, server: Option<NonZeroU64>) -> ServerMemberRead {
        if let Some(read) = before_list(application_flags(&self.client).await) {
            return read;
        }
        match from_count(self.count(server).await) {
            Some(read) => read,
            None => from_list(self.list(server).await),
        }
    }

    async fn count(&self, server: Option<NonZeroU64>) -> Result<Option<u64>, Error> {
        member_count(&self.client, known_server(server)?).await
    }

    async fn list(&self, server: Option<NonZeroU64>) -> Result<Vec<ServerMember>, Error> {
        list_members(&self.client, known_server(server)?, |member| {
            (!member.user.bot).then(|| server_member(member))
        })
        .await
    }
}

// What `keep` makes of each member of the server. Discord lists the members by ID, a page at a
// time, and only for a bot with the Server Members intent.
pub(super) async fn list_members<T>(
    client: &Client,
    server: Id<GuildMarker>,
    keep: impl Fn(Member) -> Option<T>,
) -> Result<Vec<T>, Error> {
    let mut found = Vec::new();
    let mut after = None;
    loop {
        let mut request = client.guild_members(server).limit(PAGE);
        if let Some(after) = after {
            request = request.after(after);
        }
        let page = read_list(client, request).await?;
        let full = page.len() == usize::from(PAGE);
        after = page.last().map(|member| member.user.id);
        found.extend(page.into_iter().filter_map(&keep));
        if !full {
            return Ok(found);
        }
    }
}

// One try, because the next call reads the flags again.
pub(super) async fn application_flags(client: &Client) -> Result<ApplicationFlags, Error> {
    flags_of(read_answer(client, client.current_user_application()).await?)
}

pub(super) fn flags_of(application: Application) -> Result<ApplicationFlags, Error> {
    (application.flags).ok_or_else(|| "Discord sent no flags".into())
}

pub(super) fn has_members_intent(flags: ApplicationFlags) -> bool {
    flags.intersects(
        ApplicationFlags::GATEWAY_GUILD_MEMBERS | ApplicationFlags::GATEWAY_GUILD_MEMBERS_LIMITED,
    )
}

fn server_member(member: Member) -> ServerMember {
    ServerMember {
        discord: member.user.id.into_nonzero(),
        avatar: avatar(&member.user),
        username: member.user.name,
        display_name: member.user.global_name,
        nickname: member.nick,
    }
}

// The answer when the number of members rules out the member list. Without that number, the list
// could have any length.
pub(super) fn from_count(count: Result<Option<u64>, Error>) -> Option<ServerMemberRead> {
    match count {
        Ok(Some(..=MOST_LISTED)) => None,
        Ok(_) => Some(ServerMemberRead::Large),
        Err(err) => {
            telemetry::warn_failed!(err, "cannot count the Discord members");
            Some(ServerMemberRead::Failed)
        }
    }
}

// About how many members the server has, which Discord gives in one request.
pub(super) async fn member_count(
    client: &Client,
    server: Id<GuildMarker>,
) -> Result<Option<u64>, Error> {
    let server: Guild = read_answer(client, client.guild(server).with_counts(true)).await?;
    Ok(server.approximate_member_count)
}

// The answer when the application's flags rule out the member list, which Discord would refuse
// without the intent.
pub(super) fn before_list(flags: Result<ApplicationFlags, Error>) -> Option<ServerMemberRead> {
    match flags {
        Ok(flags) if has_members_intent(flags) => None,
        Ok(_) => {
            tracing::warn!("cannot list the Discord members without the Server Members intent");
            Some(ServerMemberRead::NoIntent)
        }
        Err(err) => {
            telemetry::warn_failed!(err, "cannot read the Discord application's flags");
            Some(ServerMemberRead::Failed)
        }
    }
}

// Only a bot with the intent gets here, so a refused list says nothing about the intent.
pub(super) fn from_list(list: Result<Vec<ServerMember>, Error>) -> ServerMemberRead {
    match list {
        Ok(found) => ServerMemberRead::Members(found),
        Err(err) => {
            telemetry::warn_failed!(err, "cannot list the Discord members");
            ServerMemberRead::Failed
        }
    }
}
