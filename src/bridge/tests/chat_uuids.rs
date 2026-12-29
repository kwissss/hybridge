// Hypixel gives the UUID of the author with a guild or officer chat line.
use super::members_page::{BRIDGE_ACCOUNT, fetches};
use super::name_changes::{assert_tells_the_guild, new_name_cards, new_name_lines};
use super::player_links::{MOJANG_STEVE, steve_stored};
use super::soopy::{asked, soopy_on};
use super::*;

const LEVEL: &str = "Guild > [VIP] Steve [Member]: !level";

pub(super) fn line_from(sender: PlayerUuid, text: &str) -> Event {
    Event::ChatLine(ChatText {
        text: text.into(),
        colors: Vec::new(),
        sender: Some(sender),
    })
}

fn saves_names(actions: &[Action]) -> bool {
    (actions.iter()).any(|action| matches!(action, Action::Save(Part::PlayerNames(_))))
}

fn relays(actions: &[Action]) -> bool {
    (actions.iter()).any(|action| {
        matches!(
            action,
            Action::Post {
                post: Post::Chat(_),
                ..
            }
        )
    })
}

fn asks_for_steve() -> Fetch {
    Fetch::UuidOfName("steve".into())
}

#[test]
fn a_command_runs_by_the_uuid_of_its_line_without_a_mojang_request() {
    for chat in ["Guild", "Officer"] {
        let (mut core, now) = ready_core();
        let text = format!("{chat} > [VIP] Steve [Officer]: !level");
        let actions = core.handle(line_from(STEVE, &text), now);
        assert_eq!(fetches(&actions), [&Fetch::Profiles(STEVE)], "{chat}");
        assert!(actions.contains(&steve_stored()), "{chat}: {actions:?}");
    }
}

#[test]
fn a_command_of_a_line_without_a_uuid_waits_for_the_lookup_by_name() {
    let (mut core, now) = ready_core();
    let actions = core.handle(line(LEVEL), now);
    assert_eq!(fetches(&actions), [&asks_for_steve()]);
    let named = core.handle(fetched(asks_for_steve(), MOJANG_STEVE), now);
    assert_eq!(fetches(&named), [&Fetch::Profiles(STEVE)]);
}

#[test]
fn a_chat_line_teaches_the_player_directory_the_name_once() {
    let (mut core, now) = ready_core();
    let waits = core.handle(discord("Alice", "!level Steve"), now);
    assert_eq!(fetches(&waits), [&asks_for_steve()]);
    let hi = "Guild > [VIP] Steve [Member]: hi";
    let first = core.handle(line_from(STEVE, hi), now);
    assert_eq!(fetches(&first), [&Fetch::Profiles(STEVE)]);
    let again = core.handle(line_from(STEVE, hi), now);
    assert!(!saves_names(&again), "{again:?}");
    let without = core.handle(line(LEVEL), now);
    assert_eq!(sends_mojang(&without), Vec::<&Fetch>::new());
}

fn sends_mojang(actions: &[Action]) -> Vec<&Fetch> {
    (fetches(actions).into_iter())
        .filter(|fetch| matches!(fetch, Fetch::UuidOfName(_) | Fetch::NameOfUuid(_)))
        .collect()
}

// The bridge account got a new name after its login.
#[test]
fn the_bridge_accounts_own_line_is_known_by_its_uuid() {
    let text = "Guild > [VIP+] Lanternmoth [GM]: hi";
    for (sender, relayed) in [(BRIDGE_ACCOUNT, false), (STEVE, true)] {
        let (mut core, now) = ready_core();
        core.handle(account_login("TIDEWATERRRRRRRR"), now);
        let actions = core.handle(line_from(sender, text), now);
        assert_eq!(relays(&actions), relayed, "{actions:?}");
    }
}

#[test]
fn only_a_guild_or_officer_chat_line_uses_the_uuid() {
    let cases = [
        ("Guild > [VIP] Steve [Member]: hi", true),
        ("Guild > Steve joined.", false),
        ("Guild > Steve left.", false),
        ("[VIP] Steve joined the guild!", false),
        (
            "[VIP] Steve was kicked from the guild by [MVP+] Alex!",
            false,
        ),
        ("[VIP] Steve has requested to join the Guild!", false),
        ("From [VIP] Steve: hi", false),
        ("To [VIP] Steve: Guild > Steve: hi", false),
        ("Party > [VIP] Steve: hi", false),
        ("[VIP] Steve: Guild > Steve: hi", false),
        // No player has such a name.
        ("Guild > Steve-with-a-dash: hi", false),
    ];
    for (text, uses) in cases {
        let (mut core, now) = ready_core();
        let (actions, note) = core.handle_traced(line_from(STEVE, text), now);
        assert_eq!(saves_names(&actions), uses, "{text}: {actions:?}");
        let uuid = note.player.and_then(|player| player.uuid);
        assert_eq!(uuid, uses.then_some(STEVE), "{text}");
    }
}

// Hypixel shows the name from the player's last login, which can be older than Mojang's answer.
#[test]
fn a_new_name_in_a_chat_line_counts_once_mojang_gives_it() {
    let asks = Fetch::NameOfUuid(STEVE);
    let old = format!(r#"{{"id":"{STEVE}","name":"OldSteve"}}"#);
    for (answer, renamed) in [(MOJANG_STEVE, true), (old.as_str(), false)] {
        let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "OldSteve", 1_690_000_000)]));
        let mut actions = core.handle(line_from(STEVE, LEVEL), now);
        assert!(!saves_names(&actions), "{actions:?}");
        actions.extend(core.handle(Event::Tick, now));
        assert_eq!(fetches(&actions), [&asks, &Fetch::Profiles(STEVE)]);
        assert_eq!(new_name_cards(&actions), Vec::<&Action>::new());
        let answered = core.handle(fetched(asks.clone(), answer), now);
        if renamed {
            assert_tells_the_guild(&mut core, answered, now);
        } else {
            assert_eq!(new_name_cards(&answered), Vec::<&Action>::new());
            assert_eq!(new_name_lines(&mut core, answered, now), []);
        }
    }
}

// Mojang still gives the kept name, or gives no name.
#[test]
fn another_name_in_chat_asks_mojang_once_in_6_hours() {
    let asks = Fetch::NameOfUuid(STEVE);
    let old = format!(r#"{{"id":"{STEVE}","name":"OldSteve"}}"#);
    for (status, body) in [(200, old.as_str()), (500, "")] {
        let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "OldSteve", 1_690_000_000)]));
        let at = |seconds| now + Duration::from_secs(seconds);
        let says_hi = |core: &mut Core, seconds| {
            let hi = line_from(STEVE, "Guild > [VIP] Steve [Member]: hi");
            let mut actions = core.handle(hi, at(seconds));
            actions.extend(core.handle(Event::Tick, at(seconds)));
            sends_mojang(&actions).contains(&&asks)
        };
        assert!(says_hi(&mut core, 0), "{status}");
        core.handle(fetched_with_limit(asks.clone(), status, body, None), at(1));
        assert!(!says_hi(&mut core, 2), "{status}");
        assert!(!says_hi(&mut core, 6 * 3600 - 1), "{status}");
        assert!(says_hi(&mut core, 6 * 3600), "{status}");
    }
}

#[test]
fn a_command_about_the_new_name_asks_mojang_during_the_pause() {
    let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "OldSteve", 1_690_000_000)]));
    core.handle(line_from(STEVE, "Guild > [VIP] Steve [Member]: hi"), now);
    core.handle(Event::Tick, now);
    let failed = fetched_with_limit(Fetch::NameOfUuid(STEVE), 500, "", None);
    core.handle(failed, now);
    let actions = core.handle(discord("Alice", "!level Steve"), now);
    assert_eq!(fetches(&actions), [&asks_for_steve()]);
}

// Soopy looks the player up by name, and nobody has the kept name any more.
#[test]
fn soopy_gets_the_new_name_of_the_line_before_mojang_gives_it() {
    let kept = seen_members(&[(STEVE, "OldSteve", 1_690_000_000)]);
    let (mut core, now) = settled_core_with((soopy_on(), kept));
    let nw = line_from(STEVE, "Guild > [VIP] Steve [Member]: -nw");
    let actions = core.handle(nw, now);
    assert_eq!(asked(&actions), ["Steve: nw"]);
}
