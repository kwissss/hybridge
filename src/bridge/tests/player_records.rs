// What the player history keeps of an answer about a player.
use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::networth::profile_id;
use super::repeat_endings::tries_of;
use super::worst_names::rows;
use super::*;

const PROFILES: Fetch = Fetch::Profiles(POLARBLUNK);
const PLAYER: Fetch = Fetch::Player(POLARBLUNK);

fn long(length: usize) -> String {
    "a".repeat(length)
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

// The one record of the answer.
fn record_of(fetch: &Fetch, answer: &Value) -> Value {
    let records = player_records(fetch, &answer.to_string());
    let [record] = records.as_slice() else {
        panic!("{records:?}");
    };
    parsed(&record.data)
}

fn profile_of(member: Value) -> Value {
    json!({
        "profile_id": profile_id().to_string(),
        "cute_name": "Apple",
        "selected": true,
        "members": {POLARBLUNK.as_str(): member},
    })
}

fn profiles_answer(profiles: Vec<Value>) -> Value {
    json!({"success": true, "profiles": profiles})
}

// Adds to a member of a profile what the trim removes.
fn padded_member(member: &mut Value) {
    if let Some(member) = member.as_object_mut() {
        member.insert("loadout".into(), json!({"armor": [{"data": long(300)}, 1]}));
    }
}

fn padded(fetch: &Fetch, body: &str) -> String {
    let mut json = parsed(body);
    match fetch {
        Fetch::Profiles(player) => {
            for profile in json["profiles"].as_array_mut().into_iter().flatten() {
                if profile["profile_id"].is_null() {
                    profile["profile_id"] = profile_id().to_string().into();
                }
                for (uuid, member) in profile["members"].as_object_mut().into_iter().flatten() {
                    padded_member(member);
                    if uuid == player.as_str() {
                        member["jacobs_contest"]["contests"] =
                            json!({"1:1_1:WHEAT": {"collected": 1}});
                    } else {
                        member["leveling"] = json!({"experience": 1});
                    }
                }
            }
        }
        Fetch::Player(_) => {
            json["player"]["knownAliases"] = json!(["Steve"]);
            json["player"]["lastLogin"] = 1.into();
        }
        Fetch::Museum(_) => json["members"]
            .as_object_mut()
            .into_iter()
            .flat_map(|members| members.values_mut())
            .for_each(padded_member),
        _ => json["garden"]["text"] = long(300).into(),
    }
    json.to_string()
}

// The answer as the readers get it back from the history: with the records of all profiles.
fn read_back(fetch: &Fetch, body: &str) -> Option<String> {
    let mut records: Vec<Value> = (player_records(fetch, body).iter())
        .map(|record| parsed(&record.data))
        .collect();
    let mut whole = records.pop()?;
    for mut record in records.into_iter().rev() {
        let profile = record["profiles"][0].take();
        whole["profiles"].as_array_mut().unwrap().insert(0, profile);
    }
    Some(whole.to_string())
}

#[test]
fn each_command_reads_the_same_from_a_record_as_from_the_answer() {
    let mut from_a_record = BTreeSet::new();
    // !lastrun shows the names of the teammates, !seen the time of the last logout, and !jacob each
    // contest. A record leaves these out.
    let left_out = ["lastrun", "seen", "jacob"];
    for (command, asks, _) in rows().filter(|(command, ..)| !left_out.contains(command)) {
        let answers = |change: &mut dyn FnMut(&mut Fetched)| {
            // The data of a row can have a Steve already.
            let (mut core, now, mut events) = asks("Mossy");
            for event in &mut events {
                if let Event::Fetched(fetched) = event {
                    change(fetched);
                }
            }
            let last = events.pop().expect("a question");
            for event in events {
                core.handle(event, now);
            }
            tries_of(&mut core, last, now)
        };
        let whole = answers(&mut |_| {});
        let from_records = answers(&mut |Fetched { fetch, result }| {
            let Some(response) = result.as_mut().ok().filter(|answer| answer.status == 200) else {
                return;
            };
            if !matches!(
                fetch,
                Fetch::Profiles(_) | Fetch::Player(_) | Fetch::Museum(_) | Fetch::Garden(_)
            ) {
                return;
            }
            let read_back = read_back(fetch, &padded(fetch, &response.body))
                .unwrap_or_else(|| panic!("no record for {command}: {}", response.body));
            assert!(!read_back.contains("aaaa"), "{command}");
            response.body = read_back;
            from_a_record.insert(*command);
        });
        assert_eq!(from_records, whole, "{command}");
    }
    assert!(from_a_record.len() >= 40, "{from_a_record:?}");
}

#[test]
fn an_answer_without_data_gives_no_record() {
    let garden = Fetch::Garden(profile_id());
    let museum = Fetch::Museum(profile_id());
    let with = |id: &str, member: Value| {
        let mut profile = profile_of(member);
        profile["profile_id"] = id.into();
        profiles_answer(vec![profile])
    };
    for (label, fetch, answer, records) in [
        (
            "no profiles",
            &PROFILES,
            json!({"success": true, "profiles": null}),
            0,
        ),
        (
            "a refusal",
            &PROFILES,
            json!({"success": false, "profiles": [profile_of(json!({}))]}),
            0,
        ),
        (
            "a profile that the player left",
            &PROFILES,
            with(
                &profile_id().to_string(),
                json!({"profile": {"deletion_notice": {"timestamp": 1}}}),
            ),
            0,
        ),
        (
            "a profile without a valid ID",
            &PROFILES,
            with("Apple", json!({})),
            0,
        ),
        (
            "no player",
            &PLAYER,
            json!({"success": true, "player": null}),
            0,
        ),
        (
            "a player in a refusal",
            &PLAYER,
            json!({"success": false, "player": {}}),
            0,
        ),
        (
            "no Garden",
            &garden,
            json!({"success": false, "cause": "No result was found"}),
            0,
        ),
        (
            "a Garden that is null",
            &garden,
            json!({"success": true, "garden": null}),
            0,
        ),
        (
            "a museum that nobody shows",
            &museum,
            json!({"success": true, "members": {}}),
            0,
        ),
        (
            "a museum that is null",
            &museum,
            json!({"success": true, "members": null}),
            0,
        ),
        (
            "another request",
            &Fetch::Guild(POLARBLUNK),
            json!({"success": true, "guild": {}}),
            0,
        ),
        (
            "a profile",
            &PROFILES,
            with(&profile_id().to_string(), json!({})),
            1,
        ),
    ] {
        let found = player_records(fetch, &answer.to_string());
        assert_eq!(found.len(), records, "{label}");
    }
    assert_eq!(player_records(&PROFILES, "no JSON"), []);
}

#[test]
fn each_profile_of_an_answer_gives_a_record_of_its_own() {
    let pear = "33333333-3333-3333-3333-333333333333";
    let mut second = profile_of(json!({"leveling": {"experience": 200}}));
    second["profile_id"] = pear.into();
    let first = profile_of(json!({"leveling": {"experience": 100}}));
    let answer = profiles_answer(vec![first.clone(), second.clone()]).to_string();
    let record = |profile: ProfileId, data: Value| {
        (
            ("profile", Some(POLARBLUNK), Some(profile)),
            profiles_answer(vec![data]),
        )
    };
    let records: Vec<_> = (player_records(&PROFILES, &answer).into_iter())
        .map(|record| {
            (
                (record.kind.as_str(), record.player, record.profile),
                parsed(&record.data),
            )
        })
        .collect();
    assert_eq!(
        records,
        [
            record(profile_id(), first),
            record(ProfileId::parse(pear).unwrap(), second),
        ]
    );
}

#[test]
fn a_museum_and_a_garden_belong_to_the_profile_and_a_player_to_no_profile() {
    let museum = json!({"success": true, "members": {POLARBLUNK.as_str(): {"value": 5}}});
    let garden = json!({"success": true, "garden": {"garden_experience": 5}});
    let player = json!({"success": true, "player": {"achievements": {"a": 5}}});
    let profile = Some(profile_id());
    for (fetch, answer, belongs) in [
        (
            Fetch::Museum(profile_id()),
            museum,
            ("museum", None, profile),
        ),
        (
            Fetch::Garden(profile_id()),
            garden,
            ("garden", None, profile),
        ),
        (PLAYER, player, ("player", Some(POLARBLUNK), None)),
    ] {
        let records: Vec<_> = (player_records(&fetch, &answer.to_string()).into_iter())
            .map(|record| {
                (
                    (record.kind.as_str(), record.player, record.profile),
                    parsed(&record.data),
                )
            })
            .collect();
        assert_eq!(records, [(belongs, answer)]);
    }
}

#[test]
fn a_record_has_no_text_above_256_bytes_at_any_depth() {
    let texts = |length| json!({"a": long(length), "b": [{"c": long(length)}, long(length), 7]});
    let kept = json!({"b": [{}, 7]});
    let museum = |member: Value| json!({"success": true, "members": {POLARBLUNK.as_str(): member}});
    let garden = |garden: Value| json!({"success": true, "garden": garden});
    let player = |player: Value| json!({"success": true, "player": player});
    let profiles = |member: Value| profiles_answer(vec![profile_of(member)]);
    let answers: [(Fetch, &dyn Fn(Value) -> Value); 4] = [
        (PROFILES, &profiles),
        (PLAYER, &player),
        (Fetch::Museum(profile_id()), &museum),
        (Fetch::Garden(profile_id()), &garden),
    ];
    for (fetch, answer) in answers {
        let shorter = answer(texts(256));
        assert_eq!(record_of(&fetch, &shorter), shorter, "{fetch:?}");
        assert_eq!(
            record_of(&fetch, &answer(texts(257))),
            answer(kept.clone()),
            "{fetch:?}"
        );
    }
}

#[test]
fn a_record_has_no_farming_contests_and_keeps_the_rest_of_them() {
    let member = |contests: Value| {
        let mut member = json!({"jacobs_contest": {"perks": {"farming_level_cap": 10}}});
        if !contests.is_null() {
            member["jacobs_contest"]["contests"] = contests;
        }
        profiles_answer(vec![profile_of(member)])
    };
    let record = record_of(&PROFILES, &member(json!({"1:1_1:WHEAT": {"collected": 5}})));
    assert_eq!(record, member(Value::Null));
}

#[test]
fn a_record_keeps_only_the_collections_and_the_minions_of_other_members() {
    let kept = json!({
        "collection": {"WHEAT": 5},
        "player_data": {
            "unlocked_coll_tiers": ["WHEAT_1"],
            "crafted_generators": ["WHEAT_1"],
        },
    });
    let mut whole = kept.clone();
    whole["leveling"] = json!({"experience": 5});
    whole["player_data"]["experience"] = json!({"SKILL_FARMING": 5});
    whole["profile"] = json!({"deletion_notice": {"timestamp": 1}});
    let answer = |others: [Value; 2]| {
        let mut profile = profile_of(json!({"leveling": {"experience": 5}}));
        for (uuid, member) in [STEVE, ALEX].iter().zip(others) {
            profile["members"][uuid.as_str()] = member;
        }
        profiles_answer(vec![profile])
    };
    let record = record_of(&PROFILES, &answer([whole, json!({"leveling": {}})]));
    // What Hypixel leaves out stays missing.
    assert_eq!(record, answer([kept, json!({})]));
}

#[test]
fn a_record_holds_no_name_of_a_player() {
    let player = json!({"success": true, "player": {
        "uuid": POLARBLUNK.as_str(),
        "displayname": "PolarBlunk",
        "playername": "polarblunk",
        "knownAliases": ["PolarBlunk"],
        "knownAliasesLower": ["polarblunk"],
        "socialMedia": {"links": {"DISCORD": "polarblunk"}},
        "firstLogin": 1,
        "lastLogin": 2,
        "lastLogout": 3,
    }});
    assert_eq!(
        record_of(&PLAYER, &player),
        json!({"success": true, "player": {"uuid": POLARBLUNK.as_str(), "firstLogin": 1}})
    );

    let answer = |named: bool| {
        let mut transaction = json!({"amount": 5, "action": "DEPOSIT"});
        let mut participant = json!({"player_uuid": POLARBLUNK.as_str()});
        if named {
            transaction["initiator_name"] = "PolarBlunk".into();
            participant["display_name"] = "PolarBlunk: Archer (50)".into();
        }
        let mut profile = profile_of(json!({
            "dungeons": {"treasures": {"runs": [{"run_id": "a", "participants": [participant]}]}},
        }));
        profile["banking"] = json!({"balance": 5, "transactions": [transaction]});
        profiles_answer(vec![profile])
    };
    assert_eq!(record_of(&PROFILES, &answer(true)), answer(false));
}
