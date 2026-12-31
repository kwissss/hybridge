use super::migration_tests::{TOKEN, database_at};
use super::tests::{Folder, kept, save};
use super::*;
use crate::bridge::tests::STEVE;
use crate::bridge::{KeptGuild, NewGuild, Rank};

#[test]
fn a_database_from_before_the_kept_guild_keeps_its_rows_and_has_no_guild() {
    let folder = Folder::new("migrate-kept-guild");
    let before = (MIGRATIONS.iter())
        .position(|migration| migration.contains("CREATE TABLE kept_guild "))
        .unwrap();
    let connection = database_at(&folder, before);
    connection
        .execute_batch(&format!(
            "{TOKEN}; INSERT INTO rank_holds (uuid) VALUES ('{STEVE}');"
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    assert_eq!(kept(&store).rank_holds, [STEVE]);
    assert_eq!(kept(&store).kept_guild, None);
    let guild = |question| {
        Some(KeptGuild {
            name: "Quiet Harbor Lanterns".into(),
            members: vec![(STEVE, Some(Rank::from("Officer")))],
            question,
        })
    };
    let asked = |confirmed| {
        guild(Some(NewGuild {
            name: "MyGuild".into(),
            confirmed,
        }))
    };
    for stored in [asked(false), asked(true), guild(None), None] {
        save(&store, Part::KeptGuild(stored.clone()));
        assert_eq!(kept(&store).kept_guild, stored);
    }
}
