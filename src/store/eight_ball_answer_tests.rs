use std::ffi::OsString;

use super::tests::{Folder, member};
use super::*;
use crate::bridge::{Change, Key, SettingValue};
use crate::config;

#[test]
fn the_8ball_answers_survive_a_restart() {
    let folder = Folder::new("8ball-answers");
    let store = Store::open(&folder.database()).unwrap();
    let change = Change {
        at: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        member: member(42),
        setting: "commands.8ball_answers".into(),
        old: None,
        new: Some("ask Bob, he knows|yes!".into()),
    };
    store.change_setting(&change).unwrap();
    drop(store);

    let stored = Store::open(&folder.database()).unwrap().settings().unwrap();
    let token = ["HYBRIDGE__DISCORD__TOKEN", "t0ken"].map(OsString::from);
    let config = config::resolve([token.into()], &stored, |_| unreachable!()).unwrap();
    let answers = vec!["ask Bob, he knows".to_string(), "yes!".to_string()];
    assert_eq!(
        config.setting(Key::EightBallAnswers).0,
        &SettingValue::Answers(answers)
    );
}
