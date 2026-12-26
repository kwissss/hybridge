use super::tests::{Folder, kept, save};
use super::*;
use crate::bridge::tests::{ALEX, STEVE};
use crate::bridge::{CheckedPlace, ColeweightChange, ColeweightGain, ProfileWeight};

const DAY: u64 = 86_400;

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

fn gain(uuid: PlayerUuid, seconds: u64, gain: f64) -> ColeweightGain {
    ColeweightGain {
        uuid,
        at: at(seconds),
        since: Some(at(seconds + 1)),
        gain,
    }
}

fn profile(uuid: PlayerUuid, name: &str, weight: f64) -> ProfileWeight {
    ProfileWeight {
        uuid,
        profile: name.into(),
        weight,
        at: at(7),
    }
}

fn counted(profiles: Vec<ProfileWeight>, gains: Vec<ColeweightGain>) -> Part {
    Part::Coleweight(ColeweightChange::Counted {
        costs: Some("[1]".into()),
        profiles,
        gains,
    })
}

#[test]
fn the_coleweight_history_survives_a_restart() {
    let folder = Folder::new("coleweight");
    let store = Store::open(&folder.database()).unwrap();
    let started = |time| Part::Coleweight(ColeweightChange::Started(Some(at(time))));
    save(&store, started(5));
    save(
        &store,
        counted(vec![profile(ALEX, "Apple", 1.0)], vec![gain(ALEX, 5, 0.0)]),
    );
    // The profiles come whole, and the gains only as far as they are new.
    let profiles = vec![
        profile(STEVE, "Banana", 2.25),
        profile(STEVE, "Kiwi", 727.59),
    ];
    save(
        &store,
        counted(
            profiles.clone(),
            vec![gain(ALEX, 6, 1.5), gain(STEVE, 6, 0.0)],
        ),
    );
    save(&store, started(9));
    let places = vec![
        CheckedPlace {
            uuid: STEVE,
            at: at(6),
            place: Some(17_745),
        },
        CheckedPlace {
            uuid: ALEX,
            at: at(6),
            place: None,
        },
    ];
    save(
        &store,
        Part::Coleweight(ColeweightChange::Places(places.clone())),
    );
    drop(store);
    let history = kept(&Store::open(&folder.database()).unwrap()).coleweight;
    assert_eq!(history.last_round, Some(at(9)));
    assert_eq!(history.costs.as_deref(), Some("[1]"));
    assert_eq!(history.profiles, profiles);
    assert_eq!(
        history.gains,
        [gain(STEVE, 6, 0.0), gain(ALEX, 5, 0.0), gain(ALEX, 6, 1.5)]
    );
    assert_eq!(history.places, places);
}

#[test]
fn a_forgotten_player_leaves_no_history() {
    let folder = Folder::new("coleweight-forgotten");
    let store = Store::open(&folder.database()).unwrap();
    save(
        &store,
        counted(
            vec![profile(ALEX, "Apple", 1.0), profile(STEVE, "Apple", 2.0)],
            vec![gain(ALEX, 5, 0.0), gain(STEVE, 5, 0.0)],
        ),
    );
    save(
        &store,
        Part::Coleweight(ColeweightChange::Forgotten(vec![ALEX])),
    );
    let history = kept(&store).coleweight;
    assert_eq!(history.profiles, [profile(STEVE, "Apple", 2.0)]);
    assert_eq!(history.gains, [gain(STEVE, 5, 0.0)]);
}

#[test]
fn the_gains_stay_for_365_days() {
    let folder = Folder::new("coleweight-365-days");
    let store = Store::open(&folder.database()).unwrap();
    save(
        &store,
        counted(
            vec![],
            vec![
                gain(ALEX, DAY - 1, 1.0),
                gain(ALEX, DAY, 2.0),
                gain(STEVE, 0, 3.0),
            ],
        ),
    );
    store
        .save(
            &counted(vec![], vec![gain(STEVE, 366 * DAY, 4.0)]),
            at(366 * DAY),
        )
        .unwrap();
    assert_eq!(
        kept(&store).coleweight.gains,
        [gain(STEVE, 366 * DAY, 4.0), gain(ALEX, DAY, 2.0)]
    );
}
