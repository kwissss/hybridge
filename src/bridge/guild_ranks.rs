use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

// A guild rank's name, in the spelling it came with. Hypixel takes a rank name in any case, so
// two ranks are the same in any case.
#[derive(Debug, Clone, Default)]
pub struct Rank(String);

impl Rank {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Rank {
    fn from(name: &str) -> Self {
        Self(name.into())
    }
}

impl From<String> for Rank {
    fn from(name: String) -> Self {
        Self(name)
    }
}

impl PartialEq for Rank {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl Eq for Rank {}

impl Hash for Rank {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_ascii_lowercase().hash(state);
    }
}

impl fmt::Display for Rank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

// A rank's place in the guild's ranks. A higher rank is a greater place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Place(usize);

impl Ord for Place {
    // The member list counts from the highest rank down.
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.cmp(&self.0)
    }
}

impl PartialOrd for Place {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

// The guild's ranks in the order of the member list, highest first.
#[derive(Default)]
pub(super) struct GuildRanks(Vec<Rank>);

impl GuildRanks {
    pub(super) fn new(ranks: Vec<Rank>) -> Self {
        Self(ranks)
    }

    pub(super) fn place(&self, rank: &Rank) -> Option<Place> {
        self.0.iter().position(|known| known == rank).map(Place)
    }

    // The guild's spelling of the rank at a place.
    pub(super) fn rank(&self, place: Place) -> &Rank {
        &self.0[place.0]
    }

    // The rank in the guild's spelling, or as given when the guild does not have it.
    pub(super) fn spelling(&self, rank: &Rank) -> Rank {
        self.place(rank)
            .map_or_else(|| rank.clone(), |place| self.rank(place).clone())
    }

    pub(super) fn above(&self, place: Place) -> Option<Place> {
        place.0.checked_sub(1).map(Place)
    }

    pub(super) fn below(&self, place: Place) -> Option<Place> {
        Some(Place(place.0 + 1)).filter(|below| below.0 < self.0.len())
    }

    // Highest first.
    pub(super) fn ranks(&self) -> &[Rank] {
        &self.0
    }

    // The ranks below a place, highest first.
    pub(super) fn under(&self, place: Place) -> &[Rank] {
        &self.0[place.0 + 1..]
    }
}
