use super::database_tests::backups;
use super::migration_tests::{TOKEN, database_at};
use super::tests::{Folder, kept, save};
use super::*;
use crate::bridge::{NamedRanks, RankRule};

#[test]
fn a_database_of_version_16_keeps_its_rank_rules_and_has_no_guild_ranks() {
    let folder = Folder::new("migrate-guild-ranks");
    let connection = database_at(&folder, 16);
    connection
        .execute_batch(&format!(
            "{TOKEN}; INSERT INTO rank_rules (rank, level, place) VALUES ('Elite', 200, 0);"
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    let elite = RankRule {
        rank: "Elite".into(),
        level: Some(200),
        ..RankRule::default()
    };
    assert_eq!(kept(&store).rank_rules, [elite]);
    assert_eq!(kept(&store).guild_ranks, NamedRanks::default());
    let named = |ranks: &[&str]| NamedRanks {
        guild: "Quiet Harbor Lanterns".into(),
        ranks: ranks.iter().map(|&rank| rank.into()).collect(),
    };
    for ranks in [
        named(&["Officer", "Elite", "Member"]),
        named(&["Member", "Elite"]),
    ] {
        save(&store, Part::GuildRanks(ranks.clone()));
        assert_eq!(kept(&store).guild_ranks, ranks);
    }
    save(&store, Part::GuildRanks(NamedRanks::default()));
    assert_eq!(kept(&store).guild_ranks, NamedRanks::default());
    assert_eq!(backups(&folder), ["hybridge.db.v16.bak"]);
}
