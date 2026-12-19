use super::Core;
use super::guild_ranks::{GuildRanks, Place, Rank};

pub(super) const RANK_UNKNOWN: &str = "The bridge account's guild rank is not known yet.";

// The ranks that the bridge account can give, and the members that it can kick or move. Hypixel
// holds it to the ranks below its own. Until the member list names its rank, it reaches nobody.
pub(super) struct RankReach<'a> {
    ranks: &'a GuildRanks,
    account: Option<Place>,
}

impl<'a> RankReach<'a> {
    // The bridge account's place in the guild's ranks.
    pub(super) fn account(&self) -> Option<Place> {
        self.account
    }

    // Whether the bridge account can give the rank at the place, or act on a member there.
    pub(super) fn reaches(&self, place: Place) -> bool {
        self.account.is_some_and(|own| place < own)
    }

    pub(super) fn reaches_rank(&self, rank: &Rank) -> bool {
        self.ranks
            .place(rank)
            .is_some_and(|place| self.reaches(place))
    }

    // The ranks that the bridge account can give, highest first.
    pub(super) fn ranks(&self) -> &'a [Rank] {
        self.account.map_or(&[], |own| self.ranks.under(own))
    }
}

impl Core {
    pub(super) fn rank_reach(&self) -> RankReach<'_> {
        let account = self
            .bridge_account
            .uuid()
            .and_then(|uuid| self.member_place(uuid));
        RankReach {
            ranks: self.guild_ranks(),
            account,
        }
    }
}
