use super::PlayerUuid;

// A feature's entries that wait for a Hypixel answer about a UUID.
pub(super) struct Asking<T>(Vec<(PlayerUuid, T)>);

impl<T> Default for Asking<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Asking<T> {
    // Before ask_hypixel, which answers a cached question at once.
    pub fn push(&mut self, uuid: PlayerUuid, entry: T) {
        self.0.push((uuid, entry));
    }

    pub fn has(&self, uuid: PlayerUuid) -> bool {
        self.0.iter().any(|(asked, _)| *asked == uuid)
    }

    pub fn collect(&mut self, uuid: PlayerUuid) -> Vec<T> {
        self.collect_if(uuid, |_| true)
    }

    // For an answer about a part of the player's data, such as one profile.
    pub fn collect_if(&mut self, uuid: PlayerUuid, answered: impl Fn(&T) -> bool) -> Vec<T> {
        self.0
            .extract_if(.., |(asked, entry)| *asked == uuid && answered(entry))
            .map(|(_, entry)| entry)
            .collect()
    }

    pub fn extract_if(&mut self, mut ends: impl FnMut(&T) -> bool) -> impl Iterator<Item = T> {
        self.0
            .extract_if(.., move |(_, entry)| ends(entry))
            .map(|(_, entry)| entry)
    }

    pub fn entries(&mut self) -> impl Iterator<Item = &mut T> {
        self.0.iter_mut().map(|(_, entry)| entry)
    }
}
