use crate::answer_body::{Chunks, ReadError, read_up_to};
use crate::bridge::Fetch;

// Unpacked, and well above the normal answers. The parsed answer can take many times the size of
// its text, so a service of a third party has a lower limit than Hypixel and Mojang.
fn limit_mib(fetch: &Fetch) -> usize {
    match fetch {
        Fetch::LowestBins
        | Fetch::BestiaryFamilies
        | Fetch::Coleweight(_)
        | Fetch::ColeweightLeaderboard
        | Fetch::ColeweightCosts
        | Fetch::LatestRelease
        | Fetch::PatchNotes => 1,
        // The list of these prices can still grow.
        Fetch::NetworthPrices => 4,
        Fetch::UuidOfName(_)
        | Fetch::UuidsOfNames(_)
        | Fetch::NameOfUuid(_)
        | Fetch::Profiles(_)
        | Fetch::Player(_)
        | Fetch::OnlineStatus(_)
        | Fetch::Museum(_)
        | Fetch::Garden(_)
        | Fetch::Bingo(_)
        | Fetch::KeyCheck
        | Fetch::GuildKeyCheck
        | Fetch::Guild(_)
        | Fetch::GuildOf(_)
        | Fetch::GuildByName(_)
        | Fetch::HypixelStatus
        | Fetch::HypixelMaintenance
        | Fetch::SkyBlockVersion
        | Fetch::Election
        | Fetch::FireSales
        | Fetch::BingoEvent
        | Fetch::ItemNames
        | Fetch::Bazaar
        | Fetch::NetworthItems
        | Fetch::Collections => 32,
    }
}

pub async fn read_answer(
    fetch: &Fetch,
    host: &str,
    answer: impl Chunks,
) -> Result<Vec<u8>, ReadError> {
    read_up_to(limit_mib(fetch), host, answer).await
}

#[cfg(test)]
mod tests {
    use axum::body::Bytes;

    use super::read_answer;
    use crate::answer_body::Chunks;
    use crate::bridge::{Fetch, PlayerUuid};

    const MIB: usize = 1 << 20;

    struct Answer(Option<Bytes>);

    impl Chunks for Answer {
        async fn next(&mut self) -> reqwest::Result<Option<Bytes>> {
            Ok(self.0.take())
        }
    }

    async fn is_read(fetch: &Fetch, size: usize) -> bool {
        let answer = Answer(Some(vec![b'a'; size].into()));
        read_answer(fetch, "service.example", answer).await.is_ok()
    }

    #[tokio::test]
    async fn an_answer_above_the_limit_of_its_source_fails() {
        let steve = PlayerUuid::parse("8667ba71b85a4004af54457a9734eed7").unwrap();
        let table = [
            (Fetch::LowestBins, 1),
            (Fetch::BestiaryFamilies, 1),
            (Fetch::ColeweightLeaderboard, 1),
            (Fetch::ColeweightCosts, 1),
            (Fetch::LatestRelease, 1),
            (Fetch::PatchNotes, 1),
            (Fetch::Coleweight(steve), 1),
            (Fetch::NetworthPrices, 4),
            (Fetch::Profiles(steve), 32),
            (Fetch::ItemNames, 32),
            (Fetch::NetworthItems, 32),
            (Fetch::Bazaar, 32),
            (Fetch::Collections, 32),
            (Fetch::HypixelStatus, 32),
            (Fetch::UuidOfName("steve".into()), 32),
        ];
        for (fetch, limit_mib) in table {
            assert!(is_read(&fetch, limit_mib * MIB).await, "{}", fetch.name());
            assert!(
                !is_read(&fetch, limit_mib * MIB + 1).await,
                "{}",
                fetch.name()
            );
        }
    }
}
