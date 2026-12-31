use std::num::NonZeroU64;

use twilight_model::oauth::ApplicationFlags;

use super::members::{before_list, from_list};
use crate::bridge::{ServerMember, ServerMemberRead};

#[test]
fn the_flags_say_whether_the_member_list_is_read() {
    let cases = [
        (
            "no flags",
            Ok(ApplicationFlags::empty()),
            Some(ServerMemberRead::NoIntent),
        ),
        (
            "only other intents",
            Ok(ApplicationFlags::GATEWAY_MESSAGE_CONTENT_LIMITED
                | ApplicationFlags::GATEWAY_PRESENCE),
            Some(ServerMemberRead::NoIntent),
        ),
        ("intent", Ok(ApplicationFlags::GATEWAY_GUILD_MEMBERS), None),
        (
            "intent of a small bot",
            Ok(ApplicationFlags::GATEWAY_GUILD_MEMBERS_LIMITED),
            None,
        ),
        (
            "unreadable flags",
            Err("no answer".into()),
            Some(ServerMemberRead::Failed),
        ),
    ];
    for (case, flags, expected) in cases {
        assert_eq!(before_list(flags), expected, "{case}");
    }
}

#[test]
fn the_number_of_members_says_whether_the_member_list_is_read() {
    let cases = [
        ("the most that are read", Ok(Some(10_000)), None),
        ("one more", Ok(Some(10_001)), Some(ServerMemberRead::Large)),
        ("no count", Ok(None), Some(ServerMemberRead::Large)),
        (
            "failed count",
            Err("no answer".into()),
            Some(ServerMemberRead::Failed),
        ),
    ];
    for (case, count, expected) in cases {
        assert_eq!(super::members::from_count(count), expected, "{case}");
    }
}

#[test]
fn a_refused_member_list_does_not_blame_the_intent() {
    let refused = "Response error: status code 403, Missing Access";
    assert_eq!(from_list(Err(refused.into())), ServerMemberRead::Failed);

    let member = ServerMember {
        discord: NonZeroU64::new(7).unwrap(),
        username: "mossy".into(),
        display_name: None,
        nickname: None,
        avatar: String::new(),
    };
    assert_eq!(
        from_list(Ok(vec![member.clone()])),
        ServerMemberRead::Members(vec![member])
    );
}
