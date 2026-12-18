// The guild's ranks in the order of the member list, highest first. A rank's place is its index,
// so a lower place is a higher rank.
#[derive(Default)]
pub(super) struct GuildRanks(Vec<String>);

impl GuildRanks {
    pub(super) fn new(ranks: Vec<String>) -> Self {
        Self(ranks)
    }

    // Hypixel takes a rank name in any case.
    pub(super) fn place(&self, rank: &str) -> Option<usize> {
        self.0
            .iter()
            .position(|known| known.eq_ignore_ascii_case(rank))
    }

    // The place of a rank for sorting, with an unknown rank after every known one.
    pub(super) fn order(&self, rank: Option<&str>) -> usize {
        rank.and_then(|rank| self.place(rank))
            .unwrap_or(self.0.len())
    }

    // The guild's spelling of the rank at a place.
    pub(super) fn name(&self, place: usize) -> &str {
        &self.0[place]
    }

    pub(super) fn names(&self) -> &[String] {
        &self.0
    }
}
