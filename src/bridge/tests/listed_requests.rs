use super::auto_accept::accepts;
use super::join_requests::REQUEST;
use super::link_members::guild_list;
use super::members_page::officer_opens;
use super::offers::feed;
use super::waitlist::open_waitlist;
use super::*;

fn mojang_names_steve() -> Event {
    let fetch = Fetch::UuidOfName("steve".into());
    fetched_with_limit(fetch, 200, super::auto_links::MOJANG_STEVE, None)
}

// The directory's name for Steve is too old, so his request waits for Mojang. Gives whether the
// officers get a card, and whether auto-accept takes him.
fn after_the_answer(auto_accept: bool, list: Option<bool>) -> (bool, bool) {
    let (settings, mut kept) = open_waitlist();
    for name in &mut kept.player_names {
        if name.uuid == STEVE {
            name.at = unix_time(1_700_000_000 - 15 * 86_400);
        }
    }
    let settings = settings.with_lookups(false).with_auto_accept(auto_accept);
    let (mut core, now) = settled_core_with((settings, kept));
    let at = now + Duration::from_secs(65);
    let before_the_request = list == Some(false);
    let read = |core: &mut Core, at| {
        officer_opens(core, at);
        feed(core, guild_list(&["Steve"]), at);
    };
    if before_the_request {
        read(&mut core, at);
    }
    let requested = at + Duration::from_secs(5);
    let request = core.handle(line(REQUEST), requested);
    assert!(
        !format!("{request:?}").contains("wants to join"),
        "control: the request waits"
    );
    let answered = requested + Duration::from_secs(1);
    if list == Some(true) {
        read(&mut core, answered);
    }
    let actions = core.handle(mojang_names_steve(), answered);
    if list.is_some() {
        assert_eq!(
            format!("{:?}", core.membership(STEVE)),
            "In",
            "control: the list shows Steve"
        );
    }
    let card = format!("{actions:?}").contains("wants to join the guild");
    let sent = sends_over_time(&mut core, actions, answered);
    (card, accepts(&sent))
}

#[test]
fn a_request_ends_when_a_list_from_after_it_shows_its_player() {
    assert_eq!(
        after_the_answer(false, None),
        (true, false),
        "control: no list"
    );
    assert_eq!(
        after_the_answer(true, None),
        (false, true),
        "control: no list, auto-accept"
    );
    // The bridge can miss that a member left, so an older list does not end a request.
    assert_eq!(
        after_the_answer(false, Some(false)),
        (true, false),
        "an older list"
    );
    assert_eq!(
        after_the_answer(true, Some(false)),
        (false, true),
        "an older list, auto-accept"
    );
    let newer = [false, true].map(|auto_accept| after_the_answer(auto_accept, Some(true)));
    assert_eq!(newer, [(false, false); 2]);
}
