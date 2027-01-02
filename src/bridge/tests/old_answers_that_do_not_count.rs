// What acts on the data about a player fails after a failed read, also while a stat command still
// has an older answer. The answers of Hypixel are written by hand.
use super::auto_rank_runs::logged_in;
use super::auto_ranks::{profile, rule};
use super::commissions::did;
use super::failed_reads::{UNAVAILABLE, guild_from_level_200};
use super::guild_keys::{APPLICATION, sent};
use super::hypixel_profile_links::link_asks;
use super::join_requests::REQUEST;
use super::lookups::{answers, prefix_from, profiles};
use super::members_page::fetches;
use super::next_rank_promotions::{answered, check, failed};
use super::next_ranks::{asked, member_start, start};
use super::player_links::directory_knows;
use super::seen::OFFLINE;
use super::waitlist_level::{TRY_AGAIN, pressed, replaced, steve_is_queued};
use super::*;

const LATER: Duration = Duration::from_secs(5 * 3600);
const LEVEL: &str =
    "SkyBlock level for Steve (Apple): 200 | Total XP: 20,000 | XP for level 201: 100";

// Steve is linked and has the level 200 that the guild asks for, which !level read 5 hours ago.
fn steves_old_level() -> (Core, Instant) {
    let (mut core, now) = guild_from_level_200(true, false);
    let good = |fetch: &Fetch| fetched(fetch.clone(), &profile(STEVE, 20_000));
    let actions = check(&mut core, prefix_from(1, "!level Steve"), &good, now);
    assert_eq!(answers(&mut core, actions, now), [gc(LEVEL)]);
    (core, now + LATER)
}

#[test]
fn a_join_request_fails_its_check_while_a_stat_command_gets_the_old_answer_of_the_same_read() {
    for request_first in [true, false] {
        let (mut core, now) = steves_old_level();
        let level = || prefix_from(2, "!level Steve");
        let questions = if request_first {
            [line(REQUEST), level()]
        } else {
            [level(), line(REQUEST)]
        };
        let mut actions = Vec::new();
        for question in questions {
            actions.extend(core.handle(question, now));
        }
        assert_eq!(sent(&actions), [(profiles(STEVE), APPLICATION)]);
        // The card for the officers asks again after the auto-accept.
        for _ in 0..2 {
            actions.extend(core.handle(failed(&profiles(STEVE)), now));
        }
        let shown = format!("{actions:?}");
        let check = format!("(not checked). {UNAVAILABLE}");
        assert!(shown.contains(&check), "{shown}");
        // Without an accept.
        let level = format!("{LEVEL} (5h old)");
        assert_eq!(answers(&mut core, actions, now), [gc(&level)]);
    }
}

#[test]
fn a_press_on_join_uses_no_old_answer() {
    let (mut core, now) = steves_old_level();
    let pressed = core.handle(pressed(8, "b1"), now);
    assert_eq!(sent(&pressed), [(profiles(STEVE), APPLICATION)]);
    let ended = core.handle(failed(&profiles(STEVE)), now);
    assert_eq!(ended, [replaced("b1", TRY_AGAIN, RED)]);
    assert!(!steve_is_queued(&mut core, now));
}

// PolarBlunk's profile names the member who links and a logout, and !commissions read it 5 hours ago.
fn polarblunks_old_player_data() -> (Core, Instant) {
    let (mut core, now) = settled_core_with(Kept {
        player_names: directory_knows(&["PolarBlunk"]),
        ..Kept::default()
    });
    let named =
        r#""player":{"lastLogout":1699919353123,"socialMedia":{"links":{"DISCORD":"alice"}},"#;
    let body = did(5).replace(r#""player":{"#, named);
    let good = |fetch: &Fetch| fetched(fetch.clone(), &body);
    let asks = prefix_from(1, "!commissions PolarBlunk");
    let actions = check(&mut core, asks, &good, now);
    let line = "PolarBlunk has done 5 mining commissions.";
    assert_eq!(answers(&mut core, actions, now), [gc(line)]);
    (core, now + LATER)
}

#[test]
fn a_link_uses_no_old_answer() {
    let (mut core, now) = polarblunks_old_player_data();
    let player = Fetch::Player(POLARBLUNK);
    assert_eq!(fetches(&link_asks(&mut core, now)), [&player]);
    let ended = core.handle(failed(&player), now);
    let refused = Action::EditResponse {
        interaction: interaction("t1"),
        card: answer("Link", UNAVAILABLE, RED),
    };
    assert_eq!(ended, [refused]);
}

#[test]
fn seen_uses_no_old_answer() {
    let (mut core, now) = polarblunks_old_player_data();
    let answer = |fetch: &Fetch| match fetch {
        Fetch::OnlineStatus(_) => fetched(fetch.clone(), OFFLINE),
        _ => failed(fetch),
    };
    let actions = check(&mut core, prefix_from(2, "!seen PolarBlunk"), &answer, now);
    assert!(fetches(&actions).contains(&&Fetch::Player(POLARBLUNK)));
    assert_eq!(answers(&mut core, actions, now), [gc(UNAVAILABLE)]);
}

#[test]
fn nextrank_uses_no_old_answer() {
    let rules = vec![member_start(), rule("Elite", None, None, Some(200))];
    let (mut core, now, _) = logged_in(start(rules));
    let good = |fetch: &Fetch| fetched(fetch.clone(), &profile(ALEX, 18_850));
    let text = |level: &str| format!("**Alex**'s next rank is **Elite**.\n{level}");
    let actions = check(&mut core, asked("Alex"), &good, now);
    assert_eq!(
        answered(&actions),
        text("❌ SkyBlock level 200 (has **188**)")
    );
    let actions = check(&mut core, asked("Alex"), &failed, now + LATER);
    assert!(fetches(&actions).contains(&&profiles(ALEX)));
    assert_eq!(
        answered(&actions),
        text(
            "⚠️ SkyBlock level 200 (not checked). The Hypixel API is not available. Try again later."
        )
    );
}
