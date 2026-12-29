use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

use super::discord_text::OutsideText;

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

// A rank is outside text, so Discord text shows it escaped. Plain text takes `as_str`.
impl fmt::Display for Rank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        OutsideText::from(self.as_str()).fmt(f)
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

// The ranks that a read of the guild data named, highest first, without the Guild Master. They stay
// over a restart, because no timer may read them again.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NamedRanks {
    pub guild: String,
    pub ranks: Vec<Rank>,
}

impl NamedRanks {
    pub(super) fn of_other_guild(&self, shown: &OutsideText) -> bool {
        !self.guild.is_empty() && self.guild != shown.plain()
    }
}

pub(super) const GUILD_MASTER: &str = "Guild Master";

// The guild's ranks, highest first. The member list names only the ranks that members hold,
// and the guild data names every rank but the Guild Master, so the two come together.
#[derive(Default)]
pub(super) struct GuildRanks {
    all: Vec<Rank>,
    listed: Vec<Rank>,
    api: NamedRanks,
}

impl GuildRanks {
    pub(super) fn new(api: NamedRanks) -> Self {
        let mut ranks = Self::default();
        ranks.api(api);
        ranks
    }

    pub(super) fn named(&self) -> &NamedRanks {
        &self.api
    }

    pub(super) fn listed(&mut self, ranks: Vec<Rank>) {
        self.listed = ranks;
        self.merge();
    }

    pub(super) fn api(&mut self, named: NamedRanks) {
        self.api = named;
        self.merge();
    }

    // A rank that only the guild data names goes above the next lower rank of the guild data,
    // or at the bottom. A rank that only the member list names, such as one newer than the
    // guild data, keeps its place.
    fn merge(&mut self) {
        let mut all = self.listed.clone();
        if all.is_empty() && !self.api.ranks.is_empty() {
            all.push(GUILD_MASTER.into());
        }
        let mut at = all.len();
        for rank in self.api.ranks.iter().rev() {
            match all.iter().position(|known| known == rank) {
                Some(place) => at = place,
                None => all.insert(at, rank.clone()),
            }
        }
        self.all = all;
    }

    pub(super) fn place(&self, rank: &Rank) -> Option<Place> {
        self.all.iter().position(|known| known == rank).map(Place)
    }

    // The guild's spelling of the rank at a place.
    pub(super) fn rank(&self, place: Place) -> &Rank {
        &self.all[place.0]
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
        Some(Place(place.0 + 1)).filter(|below| below.0 < self.all.len())
    }

    // The rank that a player typed, before any characters that make a repeated command new. Only the
    // guild data names the ranks that no member holds, so without it an unknown text can be a rank.
    pub(super) fn typed(&self, text: &str) -> Option<String> {
        let known = (self.all.iter().map(Rank::as_str)).filter(|rank| {
            (text.get(..rank.len())).is_some_and(|start| start.eq_ignore_ascii_case(rank))
                && !text[rank.len()..].starts_with(char::is_alphanumeric)
        });
        match known.max_by_key(|rank| rank.len()) {
            Some(rank) => Some(rank.into()),
            None => self.api.ranks.is_empty().then(|| text.into()),
        }
    }

    // Highest first.
    pub(super) fn ranks(&self) -> &[Rank] {
        &self.all
    }

    // The ranks below a place, highest first.
    pub(super) fn under(&self, place: Place) -> &[Rank] {
        &self.all[place.0 + 1..]
    }
}
