use super::tests::{Folder, kept, member, save};
use super::*;
use crate::bridge::tests::{POLARBLUNK, STEVE, day, player_uuid, saved_days};
use crate::bridge::{
    Departure, Dice, DiceCount, GivenRank, GracePeriod, JoinDate, Kick, PendingDemotion,
    PlayerName, RowChanges, Seen, SkyBlockLevel,
};

#[test]
fn last_seen_survives_a_restart() {
    let folder = Folder::new("last-seen");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).last_seen, []);
    let seen = |uuid: PlayerUuid, at: u64| Seen {
        uuid,
        at: UNIX_EPOCH + Duration::from_secs(at),
    };
    let other = player_uuid("0123456789abcdef0123456789abcdef");
    let changes = |written: Vec<Seen>, removed: Vec<PlayerUuid>| {
        Part::LastSeen(RowChanges { written, removed })
    };
    save(
        &store,
        changes(
            vec![
                seen(STEVE, 1_700_000_000),
                seen(POLARBLUNK, 1_700_000_100),
                seen(other, 1_700_000_050),
            ],
            vec![],
        ),
    );
    // A save changes only the rows that it names.
    save(
        &store,
        changes(vec![seen(STEVE, 1_700_000_200)], vec![other]),
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).last_seen,
        [seen(POLARBLUNK, 1_700_000_100), seen(STEVE, 1_700_000_200)]
    );
}

#[test]
fn skyblock_levels_survive_a_restart_with_their_times() {
    let folder = Folder::new("skyblock-levels");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).skyblock_levels, []);
    let level = |uuid: PlayerUuid, level: u64, at: u64| SkyBlockLevel {
        uuid,
        level,
        at: UNIX_EPOCH + Duration::from_secs(at),
    };
    let other = player_uuid("0123456789abcdef0123456789abcdef");
    let changes = |written: Vec<SkyBlockLevel>, removed: Vec<PlayerUuid>| {
        Part::SkyBlockLevels(RowChanges { written, removed })
    };
    save(
        &store,
        changes(
            vec![
                level(STEVE, 120, 1_700_000_000),
                level(POLARBLUNK, 0, 1_700_000_100),
                level(other, 450, 1_700_000_050),
            ],
            vec![],
        ),
    );
    // A save changes only the rows that it names.
    save(
        &store,
        changes(vec![level(STEVE, 121, 1_700_086_400)], vec![other]),
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).skyblock_levels,
        [
            level(POLARBLUNK, 0, 1_700_000_100),
            level(STEVE, 121, 1_700_086_400)
        ]
    );
}

#[test]
fn dice_stats_survive_a_restart_with_a_row_for_each_dice() {
    let folder = Folder::new("dice-stats");
    let store = Store::open(&folder.database()).unwrap();
    let count = |uuid, dice, rolls, dry| DiceCount {
        uuid,
        dice,
        rolls,
        sixes: 2,
        sevens: 1,
        dry,
        longest_dry: 30,
        win_streak: 1,
        longest_win_streak: 3,
    };
    let changes = |written: Vec<DiceCount>| {
        Part::DiceStats(RowChanges {
            written,
            removed: vec![],
        })
    };
    let first = vec![
        count(STEVE, Dice::Normal, 40, 5),
        count(STEVE, Dice::High, 50, 6),
        count(POLARBLUNK, Dice::Normal, 60, 7),
    ];
    save(&store, changes(first));
    // A roll changes only one row.
    save(&store, changes(vec![count(STEVE, Dice::Normal, 41, 0)]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).dice_stats,
        [
            count(POLARBLUNK, Dice::Normal, 60, 7),
            count(STEVE, Dice::High, 50, 6),
            count(STEVE, Dice::Normal, 41, 0),
        ]
    );
}

#[test]
fn rank_holds_survive_a_restart() {
    let folder = Folder::new("rank-holds");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).rank_holds, []);
    let changes = |written, removed| Part::RankHolds(RowChanges { written, removed });
    save(&store, changes(vec![STEVE, POLARBLUNK], vec![]));
    // A second demotion of a member who is held already.
    save(&store, changes(vec![STEVE], vec![]));
    save(&store, changes(vec![], vec![POLARBLUNK]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).rank_holds, [STEVE]);
}

#[test]
fn the_state_of_demotions_for_a_lost_place_survives_a_restart() {
    let folder = Folder::new("rank-graces");
    let store = Store::open(&folder.database()).unwrap();
    let start = kept(&store);
    assert!(!start.ranks_adopted);
    assert_eq!(start.given_ranks, []);
    assert_eq!(start.grace_periods, []);
    assert_eq!(start.pending_demotions, []);
    let at = |seconds| UNIX_EPOCH + Duration::from_secs(seconds);
    let given = |uuid, rank: &str| GivenRank {
        uuid,
        rank: rank.into(),
    };
    let grace = |uuid, met| GracePeriod {
        uuid,
        rank: "Elite".into(),
        place: 5_000,
        until: at(1_700_604_800),
        met,
    };
    let demotion = |uuid, place| PendingDemotion {
        uuid,
        from: "Elite".into(),
        to: "Member".into(),
        needed: 5_000,
        place,
    };
    save(&store, Part::RanksAdopted(true));
    let ranks = |written, removed| Part::GivenRanks(RowChanges { written, removed });
    let both = vec![given(STEVE, "Officer"), given(POLARBLUNK, "Elite")];
    save(&store, ranks(both, vec![]));
    save(&store, ranks(vec![given(STEVE, "Elite")], vec![POLARBLUNK]));
    let graces = |written, removed| Part::GracePeriods(RowChanges { written, removed });
    let both = vec![grace(STEVE, None), grace(POLARBLUNK, None)];
    save(&store, graces(both, vec![]));
    let met = grace(STEVE, Some(at(1_700_086_400)));
    save(&store, graces(vec![met.clone()], vec![]));
    let pending = |written, removed| Part::PendingDemotions(RowChanges { written, removed });
    let both = vec![demotion(STEVE, Some(5_431)), demotion(POLARBLUNK, None)];
    save(&store, pending(both, vec![]));
    save(&store, pending(vec![], vec![STEVE]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    let state = kept(&store);
    assert!(state.ranks_adopted);
    assert_eq!(state.given_ranks, [given(STEVE, "Elite")]);
    assert_eq!(state.grace_periods, [grace(POLARBLUNK, None), met]);
    assert_eq!(state.pending_demotions, [demotion(POLARBLUNK, None)]);
    save(&store, Part::RanksAdopted(false));
    assert!(!kept(&store).ranks_adopted);
}

#[test]
fn player_names_survive_a_restart() {
    let folder = Folder::new("player-names");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).player_names, []);
    let named = |uuid: PlayerUuid, name: &str, at: u64| PlayerName {
        uuid,
        name: name.into(),
        at: UNIX_EPOCH + Duration::from_secs(at),
    };
    let other = player_uuid("0123456789abcdef0123456789abcdef");
    let changes = |written: Vec<PlayerName>, removed: Vec<PlayerUuid>| {
        Part::PlayerNames(RowChanges { written, removed })
    };
    save(
        &store,
        changes(
            vec![
                named(STEVE, "Steve", 1_700_000_000),
                named(POLARBLUNK, "PolarBlunk", 1_700_000_100),
                named(other, "Other", 1_700_000_050),
            ],
            vec![],
        ),
    );
    // A save changes only the rows that it names.
    save(
        &store,
        changes(vec![named(STEVE, "Alex", 1_700_000_200)], vec![other]),
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).player_names,
        [
            named(POLARBLUNK, "PolarBlunk", 1_700_000_100),
            named(STEVE, "Alex", 1_700_000_200)
        ]
    );
}

#[test]
fn join_dates_survive_a_restart_by_uuid() {
    let folder = Folder::new("join-dates");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).join_dates, []);
    let date = |uuid: PlayerUuid, joined: u64, celebrated: Option<u64>| JoinDate {
        uuid,
        joined: UNIX_EPOCH + Duration::from_secs(joined),
        celebrated: celebrated.map(|at| UNIX_EPOCH + Duration::from_secs(at)),
    };
    save(
        &store,
        Part::JoinDates(vec![date(STEVE, 1_700_000_000, None)]),
    );
    save(
        &store,
        Part::JoinDates(vec![
            date(STEVE, 1_700_000_000, Some(1_731_546_000)),
            date(POLARBLUNK, 1_600_000_000, None),
        ]),
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).join_dates,
        [
            date(POLARBLUNK, 1_600_000_000, None),
            date(STEVE, 1_700_000_000, Some(1_731_546_000))
        ]
    );
}

#[test]
fn departures_keep_every_row_across_a_restart() {
    let folder = Folder::new("departures");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).departures, []);
    let departure = |at: u64, kick: Option<Kick>| Departure {
        uuid: STEVE,
        at: UNIX_EPOCH + Duration::from_secs(at),
        kick,
    };
    let rows = [
        departure(1_600_000_000, None),
        departure(
            1_650_000_000,
            Some(Kick::Game {
                by: Some(player_uuid("ec561538f3fd461daff5086b22154bce")),
            }),
        ),
        departure(1_660_000_000, Some(Kick::Game { by: None })),
        departure(
            1_700_000_000,
            Some(Kick::Discord {
                officer: member(1_234_567_890_123_456_789),
                reason: "spam".into(),
            }),
        ),
    ];
    save(&store, Part::Departures(rows[..1].to_vec()));
    save(&store, Part::Departures(rows.to_vec()));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).departures, rows);
}

// A save deletes the days more than 365 days before its time, and keeps the days of a member
// whom it does not name, such as one who left the guild.
#[test]
fn guild_experience_keeps_365_days_and_the_days_of_members_who_left() {
    let folder = Folder::new("guild-experience");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(saved_days(&folder.database()), []);
    save(
        &store,
        Part::GuildExperience(vec![
            day(STEVE, "2025-12-20", 10),
            day(STEVE, "2025-12-21", 20),
            day(POLARBLUNK, "2025-12-21", 30),
        ]),
    );
    // 2026-12-21 12:00 UTC.
    let now = UNIX_EPOCH + Duration::from_secs(1_797_854_400);
    store
        .save(
            &Part::GuildExperience(vec![day(STEVE, "2026-12-21", 40)]),
            now,
        )
        .unwrap();
    drop(store);
    assert_eq!(
        saved_days(&folder.database()),
        [
            day(POLARBLUNK, "2025-12-21", 30),
            day(STEVE, "2025-12-21", 20),
            day(STEVE, "2026-12-21", 40),
        ]
    );
}
