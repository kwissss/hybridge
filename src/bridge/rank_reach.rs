use super::Core;
use super::guild_ranks::GuildRanks;

pub(super) const RANK_UNKNOWN: &str = "The bridge account's guild rank is not known yet.";

// The ranks that the bridge account can give, and the members that it can kick or move. Hypixel
// holds it to the ranks below its own. Until the member list names its rank, it reaches nobody.
pub(super) struct RankReach<'a> {
    ranks: &'a GuildRanks,
    account: Option<usize>,
}

impl<'a> RankReach<'a> {
    // The bridge account's place in the guild's ranks.
    pub(super) fn account(&self) -> Option<usize> {
        self.account
    }

    // Whether the bridge account can give the rank at the place, or act on a member there.
    pub(super) fn reaches(&self, place: usize) -> bool {
        self.account.is_some_and(|own| place > own)
    }

    pub(super) fn reaches_rank(&self, rank: &str) -> bool {
        self.ranks
            .place(rank)
            .is_some_and(|place| self.reaches(place))
    }

    // The ranks that the bridge account can give, highest first.
    pub(super) fn ranks(&self) -> &'a [String] {
        let names = self.ranks.names();
        let below = self.account.map_or(names.len(), |own| own + 1);
        &names[below..]
    }
}

impl Core {
    pub(super) fn rank_reach(&self) -> RankReach<'_> {
        let ranks = self.guild_ranks();
        let account = self
            .bridge_account
            .uuid()
            .and_then(|uuid| self.listed_rank(uuid))
            .and_then(|rank| ranks.place(rank));
        RankReach { ranks, account }
    }
}
