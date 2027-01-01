use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use super::chat_line::Notification;
use super::directory::{Missing, Player, Waiting};
use super::guild_ranks::{GuildRanks, NamedRanks, Place, Rank};
use super::new_members::NewMembers;
use super::shown_name::ShownName;
use super::{Action, Core, Part, PlayerUuid};

mod old_names;
mod other_guild;
mod pending;
mod read;

use other_guild::GuildCheck;
pub(super) use other_guild::News;
pub use other_guild::{KeptGuild, NewGuild};

// A full look at the member list catches changes that guild notifications missed.
const REFRESH: Duration = Duration::from_secs(6 * 3600);
// Guild notifications keep the members and ranks current between reads, but not the online
// dots, which change most often. A page that shows them reads the list again after a minute,
// so a burst of page opens sends one /g members.
const RECENT: Duration = Duration::from_secs(60);

// What a feature asks of the member list.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum ListWanted {
    // A list read after the request.
    Fresh,
    // A list read in the last minute.
    Recent,
    // A list that tells of each player whether they are in the guild. A failed lookup of a
    // listed name goes again only with a new list, and a lookup still on its way answers first.
    Known,
}

// Whether a player is in the guild, as the member list shows it. Compare only `In` with `==`. A
// `match` that names each of the others makes the compiler ask every reader about MaybeRenamed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Membership {
    In,
    // The player left, or no listed name can be theirs. Without a Hypixel API key, a member whom
    // the list shows by an old name can be Outside too.
    Outside,
    // No list since the start, or a listed name whose lookup has not answered or failed, which
    // can be this player's.
    Unknown,
    // The list does not have the player, but it can show them by an old name. Only a list after
    // their next login to Hypixel, the guild data, or the answer for a listed name whose lookup
    // is open or failed tells more.
    MaybeRenamed,
}

impl Membership {
    // Whether what a member has or gets as a member may go for good, such as a role or a record.
    pub(super) fn may_take_away(self) -> bool {
        match self {
            Self::Outside => true,
            Self::In | Self::Unknown | Self::MaybeRenamed => false,
        }
    }

    // Whether what somebody asks for now, such as a ban, takes the player for an outsider.
    // Otherwise an officer could not ban a renamed member until the next login.
    pub(super) fn treat_as_outsider(self) -> bool {
        match self {
            Self::Outside | Self::MaybeRenamed => true,
            Self::In | Self::Unknown => false,
        }
    }

    // Whether to wait for the next answer about the list. No answer names a renamed member before
    // their next login, so with a wait, one such player would stop the whole waitlist.
    pub(super) fn wait_for_list(self) -> bool {
        match self {
            Self::Unknown => true,
            Self::In | Self::Outside | Self::MaybeRenamed => false,
        }
    }

    // Whether everything about the player stays as it is until the bridge knows more, such as the
    // roles of a linked member.
    pub(super) fn leave_as_is(self) -> bool {
        match self {
            Self::Unknown | Self::MaybeRenamed => true,
            Self::In | Self::Outside => false,
        }
    }
}

// What the member list tells the features that read it.
pub(super) enum ListAnnouncement {
    // A full list came, with the names that had an online dot, and whether the bridge
    // account's rank differs from the last list.
    Listed {
        online: Vec<String>,
        account_rank_changed: bool,
        // At least half of the other members known before this list are in it.
        others_stayed: bool,
        // The bridge account left its guild after the bridge asked for the list.
        before_leave: bool,
    },
    // Hypixel did not show the list, so the old one stays.
    Failed,
    // A player joined the guild between full lists. Changed follows with the UUID.
    Joined,
    // A pending name got this UUID.
    Named(PlayerUuid),
    // The member with this UUID joined, left, or got a rank.
    Changed(PlayerUuid),
    // Every pending name that the member list asked the player directory for has an answer,
    // a UUID or none.
    Settled,
}

// A listed member as the features read them.
pub(super) struct Member<'a> {
    // None while the listed name is pending.
    pub uuid: Option<PlayerUuid>,
    // The player directory's name for the UUID, or the listed name while pending.
    pub name: ShownName,
    pub rank: Option<&'a Rank>,
}

#[derive(Default)]
pub(super) struct MemberList {
    // By UUID, with the guild rank if known.
    members: HashMap<PlayerUuid, Option<Rank>>,
    // By lowercase name, the listed names that the player directory cannot turn into a UUID
    // yet, with the name as listed and the guild rank if known.
    pending: HashMap<String, (String, Option<Rank>)>,
    // The pending names whose lookup has not answered yet.
    finding: Waiting<()>,
    // By lowercase name, the pending names whose lookup failed. The next list asks again.
    failed: HashSet<String>,
    // The members whom a guild notification showed leaving since the last full list.
    left: Vec<PlayerUuid>,
    // Until the first full list, member and rank roles stay as they are.
    known: bool,
    ranks: GuildRanks,
    reading: bool,
    // A cut list was logged since the last full list, so its retries log nothing.
    cut_logged: bool,
    // When the last full list came.
    read_at: Option<Instant>,
    next_refresh: Option<Instant>,
    new_members: NewMembers,
    guild: GuildCheck,
}

impl MemberList {
    pub(super) fn new(named: NamedRanks, kept: Option<KeptGuild>) -> Self {
        Self {
            ranks: GuildRanks::new(named),
            guild: GuildCheck::new(kept),
            ..Self::default()
        }
    }

    fn read_sent(&mut self) {
        self.reading = true;
        self.new_members.read_sent();
    }

    // Pending names whose lookup has not answered or failed, which can be any player's. A name
    // that Mojang gives no player is an old name. It does not count here, or one renamed member
    // would leave the membership of every other player unknown.
    fn has_unknown(&self) -> bool {
        !self.finding.is_empty() || !self.failed.is_empty()
    }

    // Only a list without unknown names or a guild notification shows that a member is outside
    // the guild. It never gives MaybeRenamed, which needs the guild data.
    fn membership(&self, uuid: PlayerUuid) -> Membership {
        if !self.known {
            Membership::Unknown
        } else if self.members.contains_key(&uuid) {
            Membership::In
        } else if !self.has_unknown() || self.left.contains(&uuid) {
            Membership::Outside
        } else {
            Membership::Unknown
        }
    }
}

impl Core {
    // Only the member list shows whether the bridge account is in a guild, so a login reads it
    // ahead of the lines that wait.
    pub(super) fn member_list_on_login(&mut self) {
        self.member_list.next_refresh = None;
        // A read that the lost connection left without an answer would take the lines of the new list.
        self.runner.forget_sent(read::G_MEMBERS);
        self.guild_unchecked();
        self.member_list_joined();
    }

    pub(super) fn member_list_tick(&mut self, now: Instant) {
        if !self.connections.minecraft() || !self.bridge_account.may_read_member_list() {
            return;
        }
        let list = &mut self.member_list;
        let refresh = list.next_refresh.is_none_or(|next| now >= next);
        if refresh {
            list.next_refresh = Some(now + REFRESH);
        }
        if (refresh || list.new_members.read_due(now)) && !list.reading {
            self.read_member_list();
        }
    }

    // A request joins a read that is already on its way.
    pub(super) fn want_member_list(&mut self, wanted: ListWanted, now: Instant) {
        let list = &self.member_list;
        let read = match wanted {
            ListWanted::Fresh => true,
            ListWanted::Recent => list.read_at.is_none_or(|at| now - at >= RECENT),
            ListWanted::Known => {
                !list.known || (list.finding.is_empty() && !list.failed.is_empty())
            }
        };
        if read && !list.reading {
            self.read_member_list();
        }
    }

    // Joins, leaves, kicks, and rank changes come as guild notifications, between full lists,
    // after the lookup of the notification's player. `at` is when the notification came. A name
    // without a UUID stays pending.
    pub(super) fn member_list_notification(
        &mut self,
        kind: Notification,
        text: &str,
        asked: &str,
        found: Result<&Player, Missing>,
        at: Instant,
        now: Instant,
    ) -> Vec<Action> {
        let player = found.ok();
        let rank = match kind {
            Notification::JoinedGuild => None,
            Notification::Promoted | Notification::Demoted => Some(Rank::from(
                text.rsplit(" to ").next().unwrap_or_default().trim(),
            )),
            Notification::LeftGuild | Notification::Kicked => {
                return self.member_left(asked, player, now);
            }
            // The line does not say which rank the old Guild Master has now.
            Notification::Transferred => {
                self.want_member_list(ListWanted::Fresh, now);
                return vec![];
            }
            _ => return vec![],
        };
        let key = asked.to_ascii_lowercase();
        let uuid = player.map(|player| player.uuid);
        if kind == Notification::JoinedGuild {
            self.member_list.new_members.joined(&key, uuid, at);
            if let Some(uuid) = uuid {
                self.lookups.outside_refusals.joined(uuid, at);
            }
        } else {
            self.member_list.new_members.settled(&key, uuid);
        }
        let Some(player) = player else {
            if found.err() == Some(Missing::Unavailable) {
                self.member_list.failed.insert(key.clone());
            }
            self.member_list.pending.insert(key, (asked.into(), rank));
            return vec![];
        };
        let mut actions = Vec::new();
        let uuid = player.uuid;
        // Before the announcement, because its readers look for the player in the list.
        let unseen = self.member_list.members.insert(uuid, rank).is_none();
        if unseen && kind != Notification::JoinedGuild {
            // The change adds the player to the kept guild, so the next list no longer shows that
            // they came back.
            if self.kept_guild_lacks(uuid) {
                actions.extend(self.end_first_listed(uuid));
            }
            actions.extend(self.joins_missed(&[uuid], now));
        }
        if kind == Notification::JoinedGuild {
            actions.extend(self.list_announced(ListAnnouncement::Joined, now));
        }
        actions.extend(self.list_announced(ListAnnouncement::Changed(uuid), now));
        actions
    }

    fn member_left(&mut self, asked: &str, player: Option<&Player>, now: Instant) -> Vec<Action> {
        let key = asked.to_ascii_lowercase();
        self.member_list.pending.remove(&key);
        self.member_list.failed.remove(&key);
        let uuid = player.map(|player| player.uuid);
        self.member_list.new_members.settled(&key, uuid);
        let Some(player) = player else {
            // Only a new list shows whose name it was.
            self.want_member_list(ListWanted::Fresh, now);
            return vec![];
        };
        self.member_list.members.remove(&player.uuid);
        self.guild_data.member_left(player.uuid);
        self.member_list.left.push(player.uuid);
        self.list_announced(ListAnnouncement::Changed(player.uuid), now)
    }

    // Until the first full list, no member counts as listed or not.
    pub(super) fn member_list_known(&self) -> bool {
        self.member_list.known
    }

    // Why the pages that show the member list can't open: the bridge never read one, and can't
    // read one now.
    pub(super) fn member_list_missing(&self) -> Option<&'static str> {
        if self.member_list_known() {
            return None;
        }
        if !self.connections.minecraft() {
            return Some(match self.bridge_account.name() {
                None => "Needs the bridge account logged in",
                Some(_) => "Needs the bridge account connected to Hypixel",
            });
        }
        self.bridge_account
            .outside_guild()
            .then_some("Needs the bridge account in a guild")
    }

    pub(super) fn member_list_reading(&self) -> bool {
        self.member_list.reading
    }

    pub(super) fn guild_ranks(&self) -> &GuildRanks {
        &self.member_list.ranks
    }

    // The ranks of the guild data. The answer about the guild that the bridge account left can still
    // come.
    pub(super) fn guild_data_ranks(&mut self, named: NamedRanks) -> Option<Action> {
        let other = (self.shown_guild.name()).is_some_and(|shown| named.of_other_guild(shown));
        if other || *self.member_list.ranks.named() == named {
            return None;
        }
        self.member_list.ranks.api(named.clone());
        Some(Action::Save(Part::GuildRanks(named)))
    }

    // The bridge account can have moved to another guild while the bridge was off.
    fn forget_other_guilds_ranks(&mut self) -> Option<Action> {
        let shown = self.shown_guild.name()?;
        if !self.guild_ranks().named().of_other_guild(shown) {
            return None;
        }
        self.lookups.forget_guild();
        Some(self.forget_guild_ranks())
    }

    // Hypixel does not find a rank that the last read of the guild named.
    pub(super) fn guild_rank_missing(&mut self, rank: &Rank) -> Option<Action> {
        let named = self.guild_ranks().named().ranks.contains(rank);
        named.then(|| self.forget_guild_ranks())
    }

    fn forget_guild_ranks(&mut self) -> Action {
        self.member_list.ranks.api(NamedRanks::default());
        Action::Save(Part::GuildRanks(NamedRanks::default()))
    }

    // A pending name is not the name that Mojang gave a player after the list was read, or that
    // answer would have named it. Whatever Mojang answers for the pending name then, it is not
    // this player's.
    pub(super) fn membership(&self, uuid: PlayerUuid) -> Membership {
        let list = &self.member_list;
        let membership = match (list.membership(uuid), list.read_at) {
            (Membership::Unknown, Some(read_at))
                if self.directory.named_since(uuid, self.wall_time(read_at)) =>
            {
                Membership::Outside
            }
            (membership, _) => membership,
        };
        if membership == Membership::Outside && self.maybe_renamed(uuid) {
            return Membership::MaybeRenamed;
        }
        membership
    }

    // Counts only a full list or a join from after `since`, because an older list can still show a
    // player whose leave the bridge missed.
    pub(super) fn listed_since(&self, uuid: PlayerUuid, since: Instant) -> bool {
        let list = &self.member_list;
        let newer = list.read_at.is_some_and(|at| at > since)
            || list.new_members.saw_join_since(uuid, since);
        newer && list.membership(uuid) == Membership::In
    }

    // The guild rank of a listed member, if known.
    pub(super) fn listed_rank(&self, uuid: PlayerUuid) -> Option<&Rank> {
        self.member_list.members.get(&uuid)?.as_ref()
    }

    // The place of a listed member's rank, if known.
    pub(super) fn member_place(&self, uuid: PlayerUuid) -> Option<Place> {
        self.guild_ranks().place(self.listed_rank(uuid)?)
    }

    pub(super) fn listed_members(&self) -> Vec<Member<'_>> {
        let list = &self.member_list;
        let members = list.members.iter().map(|(uuid, rank)| Member {
            uuid: Some(*uuid),
            name: self.shown_name(uuid),
            rank: rank.as_ref(),
        });
        let pending = list.pending.values().map(|(name, rank)| Member {
            uuid: None,
            name: ShownName::new(name),
            rank: rank.as_ref(),
        });
        members.chain(pending).collect()
    }

    // By rank from highest to lowest, and by name within a rank. A member who joined after the
    // list has no known rank, so they come last.
    pub(super) fn members_by_rank(&self) -> Vec<Member<'_>> {
        let ranks = &self.member_list.ranks;
        let mut members = self.listed_members();
        members.sort_by_key(|member| {
            let place = member.rank.and_then(|rank| ranks.place(rank));
            (Reverse(place), member.name.plain().to_ascii_lowercase())
        });
        members
    }
}
