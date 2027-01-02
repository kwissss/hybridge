use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use tracing::Level;

use crate::bridge::Fetch;

const WARNS_FROM: u32 = 3;

// The failed reads in a row of each list of Hypixel's status page. Nobody waits for such a read,
// and the next one, 5 minutes later, makes up for it. The clones share the counts.
#[derive(Clone, Default)]
pub struct FailedReads {
    status: Arc<AtomicU32>,
    maintenance: Arc<AtomicU32>,
}

impl FailedReads {
    fn in_a_row(&self, fetch: &Fetch) -> Option<&AtomicU32> {
        match fetch {
            Fetch::HypixelStatus => Some(&self.status),
            Fetch::HypixelMaintenance => Some(&self.maintenance),
            _ => None,
        }
    }

    pub fn answered(&self, fetch: &Fetch) {
        if let Some(failed) = self.in_a_row(fetch) {
            failed.store(0, Ordering::Relaxed);
        }
    }

    pub fn failed(&self, fetch: &Fetch) -> Level {
        // The core counts these, because an answer without patch notes is a failed read too. It
        // logs the warning.
        if *fetch == Fetch::PatchNotes {
            return Level::INFO;
        }
        match self.in_a_row(fetch) {
            Some(failed) if failed.fetch_add(1, Ordering::Relaxed) + 1 < WARNS_FROM => Level::INFO,
            _ => Level::WARN,
        }
    }
}

#[cfg(test)]
mod tests {
    use tracing::Level;

    use super::FailedReads;
    use crate::bridge::{Fetch, PlayerUuid};

    const LISTS: [Fetch; 2] = [Fetch::HypixelStatus, Fetch::HypixelMaintenance];

    // Each failure goes through a clone of its own, as each request does.
    fn failures(reads: &FailedReads, fetch: &Fetch, count: usize) -> Vec<Level> {
        (0..count).map(|_| reads.clone().failed(fetch)).collect()
    }

    #[test]
    fn a_list_of_the_status_page_warns_from_the_third_failed_read_in_a_row() {
        for list in LISTS {
            let reads = FailedReads::default();
            assert_eq!(
                failures(&reads, &list, 4),
                [Level::INFO, Level::INFO, Level::WARN, Level::WARN],
                "{list:?}"
            );
        }
    }

    #[test]
    fn an_answer_of_a_list_starts_its_count_again() {
        for list in LISTS {
            let reads = FailedReads::default();
            failures(&reads, &list, 2);
            reads.clone().answered(&list);
            assert_eq!(
                failures(&reads, &list, 3),
                [Level::INFO, Level::INFO, Level::WARN],
                "{list:?}"
            );
        }
    }

    #[test]
    fn a_list_counts_neither_the_failures_nor_the_answers_of_the_other() {
        let [status, maintenance] = LISTS;
        for (list, other) in [(&status, &maintenance), (&maintenance, &status)] {
            let reads = FailedReads::default();
            failures(&reads, other, 2);
            assert_eq!(failures(&reads, list, 2), [Level::INFO; 2], "{list:?}");
            reads.answered(other);
            assert_eq!(failures(&reads, list, 1), [Level::WARN], "{list:?}");
        }
    }

    #[test]
    fn a_failed_read_of_the_patch_notes_leaves_the_warning_to_the_core() {
        let reads = FailedReads::default();
        assert_eq!(failures(&reads, &Fetch::PatchNotes, 4), [Level::INFO; 4]);
    }

    #[test]
    fn a_failed_read_for_a_member_warns_the_first_time() {
        let uuid = PlayerUuid::parse("0123456789abcdef0123456789abcdef").unwrap();
        let reads = FailedReads::default();
        assert_eq!(
            failures(&reads, &Fetch::Profiles(uuid), 2),
            [Level::WARN; 2]
        );
    }
}
