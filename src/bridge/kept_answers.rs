use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

use super::fetches::Fetch;

// Of the compressed answers about players. The pod has 128 MiB in all, and one answer has 2 MB on
// average and up to 5 before the compression. The profiles of one player, measured on 2026-12-29,
// took 1.06 MB after it, so 15 of that size fit.
const KEPT_BYTES: usize = 16 << 20;

// How long an answer about a player stands in for a failed read.
const OLD_COUNTS: Duration = Duration::from_secs(24 * 3600);

// The answers of the Hypixel API that still count, and older ones about players for the failed reads.
#[derive(Default)]
pub(super) struct KeptAnswers(HashMap<Fetch, KeptAnswer>);

struct KeptAnswer {
    at: Instant,
    // A question asks Hypixel again from then on.
    expires: Instant,
    // Compressed.
    body: Vec<u8>,
}

impl KeptAnswers {
    // The body, and when the API gave it.
    pub fn get(&self, fetch: &Fetch, now: Instant) -> Option<(String, Instant)> {
        let kept = (self.0.get(fetch)).filter(|kept| now < kept.expires)?;
        Some((decompressed(&kept.body), kept.at))
    }

    // The same after a failed read, also from an answer that no longer counts.
    pub fn old(&self, fetch: &Fetch, now: Instant) -> Option<(String, Instant)> {
        let kept = (self.0.get(fetch)).filter(|kept| stands_in(fetch, kept, now))?;
        Some((decompressed(&kept.body), kept.at))
    }

    pub fn drop_expired(&mut self, now: Instant) {
        (self.0).retain(|fetch, kept| now < kept.expires || stands_in(fetch, kept, now));
    }

    pub fn forget_guild(&mut self) {
        self.0.retain(|fetch, _| !matches!(fetch, Fetch::Guild(_)));
    }

    // The oldest answers go first. A new one that is too large alone still counts for its time. The
    // guild's answer stays, because it is what limits the reads of the guild.
    fn make_room(&mut self, bytes: usize) {
        let about_player = |(fetch, _): &(&Fetch, &KeptAnswer)| !matches!(fetch, Fetch::Guild(_));
        let mut size: usize = (self.0.iter().filter(about_player))
            .map(|(_, kept)| kept.body.len())
            .sum();
        while size + bytes > KEPT_BYTES
            && let Some(oldest) = (self.0.iter().filter(about_player))
                .min_by_key(|(_, kept)| kept.at)
                .map(|(fetch, _)| fetch.clone())
        {
            let gone = self.0.remove(&oldest);
            size -= gone.map_or(0, |kept| kept.body.len());
        }
    }

    pub fn keep(&mut self, fetch: Fetch, body: &str, now: Instant, ttl: Duration) {
        let kept = KeptAnswer {
            at: now,
            expires: now + ttl,
            body: compressed(body),
        };
        // It takes the place of the last answer to the same fetch, so no other one goes for that.
        self.0.remove(&fetch);
        self.make_room(kept.body.len());
        self.0.insert(fetch, kept);
    }
}

fn stands_in(fetch: &Fetch, kept: &KeptAnswer, now: Instant) -> bool {
    !matches!(fetch, Fetch::Guild(_)) && now.duration_since(kept.at) < OLD_COUNTS
}

// The core waits for this, so the speed counts more than the last few percent of the size.
fn compressed(body: &str) -> Vec<u8> {
    let mut zlib = ZlibEncoder::new(Vec::new(), Compression::fast());
    zlib.write_all(body.as_bytes())
        .expect("writing to a Vec does not fail");
    zlib.finish().expect("writing to a Vec does not fail")
}

fn decompressed(body: &[u8]) -> String {
    let mut text = String::new();
    ZlibDecoder::new(body)
        .read_to_string(&mut text)
        .expect("the cache holds what compressed gave");
    text
}
