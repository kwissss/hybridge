use super::auto_accept::accept_audit;
use super::auto_ranks::profile;
use super::coleweight::{GOOD, asked, at_place, coleweight, coleweight_on, hidden, throttled};
use super::join_requests::{
    CARD, JOINED, NO_STATS, NOT_BANNED, READ, REQUEST, request_card, request_post,
};
use super::lookups::{answered, profiles};
use super::panel::{member_press, panel_press};
use super::player_links::{MOJANG_STEVE, directory_knows, link};
use super::*;

pub(super) const LINKED: &str = "🔗 Linked to <@8>.";
const LEVEL: &str = "📈 SkyBlock level 200.";
pub(super) const GOOD_LINE: &str = "⛏️ 727.59 Coleweight (Banana), place 17,745.";
// Five seconds after connected_core.
const READ_LATE: &str = "-# Updated <t:1700000007:R>.";
const HIDDEN_LINE: &str = "⛏️ No Coleweight, because the SkyBlock API is hidden.";
const FAILED_LINE: &str =
    "⛏️ Couldn't check the Coleweight. The Coleweight service didn't answer. Try again later.";
const LEVEL_WAITS: &str = "📈 Still looking up the SkyBlock level.";
const COLEWEIGHT_WAITS: &str = "⛏️ Still looking up the Coleweight.";

pub(super) fn seconds(count: u64) -> Duration {
    Duration::from_secs(count)
}

// The player directory knows Steve, and he is linked.
pub(super) fn linked_steve(settings: Settings) -> (Settings, Kept) {
    let kept = Kept {
        links: vec![link(8, "Steve")],
        player_names: directory_knows(&["Steve"]),
        ..Kept::default()
    };
    (settings, kept)
}

// Officers decide, and no Hypixel key is set, so only the Coleweight is looked up.
pub(super) fn officers_decide() -> Settings {
    coleweight_on().with_lookups(false)
}

pub(super) fn least_5000() -> Settings {
    officers_decide()
        .with_auto_accept(true)
        .with_max_coleweight_place(Some(5_000))
}

pub(super) fn posts(actions: Vec<Action>) -> Vec<Action> {
    let mut posts = untagged(actions);
    posts.retain(|action| matches!(action, Action::Post { .. }));
    posts
}

pub(super) fn accepts(actions: &[Action]) -> bool {
    super::auto_accept::accepts(actions)
}

// The card of Steve's request with these lines under the link and the ban.
fn card(lines: &[&str], note: &str) -> Action {
    let facts = [&[LINKED, NOT_BANNED], lines].concat();
    known(request_post("Steve", &facts, note, true), STEVE)
}

fn edited(lines: &[&str], note: &str) -> Action {
    let facts = [&[LINKED, NOT_BANNED], lines].concat();
    let edit = Action::EditMessage {
        message: CARD,
        card: request_card("Steve", &facts, note, true),
        enabled: true,
        pings: Vec::new(),
    };
    known(edit, STEVE)
}

fn not_taken(why: &str) -> String {
    format!("Auto-accept didn't take this player, because {why}.")
}

#[test]
fn the_card_shows_the_coleweight_without_a_minimum_place() {
    for (label, answer, line) in [
        ("good", fetched(coleweight(STEVE), GOOD), GOOD_LINE),
        ("hidden", fetched(coleweight(STEVE), &hidden()), HIDDEN_LINE),
        ("failed", answered(coleweight(STEVE), 502, ""), FAILED_LINE),
        ("throttled", throttled(STEVE, None), FAILED_LINE),
    ] {
        let (mut core, now) = connected_core_with(linked_steve(officers_decide()));
        let request = core.handle(line_of_request(), now);
        assert_eq!(asked(&request), [coleweight(STEVE)], "{label}");
        assert_eq!(posts(request), [], "{label}");
        assert_eq!(
            posts(core.handle(answer, now)),
            [card(&[line], "")],
            "{label}"
        );
    }
}

#[test]
fn the_card_escapes_the_name_of_the_profile() {
    let (mut core, now) = connected_core_with(linked_steve(officers_decide()));
    core.handle(line_of_request(), now);
    let body = super::coleweight::changed(|body| body["profile"] = "**<@7>**".into());
    let line = r"⛏️ 727.59 Coleweight (\*\*\<\@7>\*\*), place 17,745.";
    assert_eq!(
        posts(core.handle(fetched(coleweight(STEVE), &body), now)),
        [card(&[line], "")]
    );
}

pub(super) fn line_of_request() -> Event {
    line(REQUEST)
}

#[test]
fn the_card_shows_the_level_and_the_coleweight_once_both_are_there() {
    let level = || fetched(profiles(STEVE), &profile(STEVE, 20_000));
    let weight = || fetched(coleweight(STEVE), GOOD);
    for answers in [[level(), weight()], [weight(), level()]] {
        let (mut core, now) = connected_core_with(linked_steve(coleweight_on()));
        let request = core.handle(line_of_request(), now);
        assert!(
            request.contains(&Action::Fetch(profiles(STEVE))),
            "{request:?}"
        );
        assert!(
            request.contains(&Action::Fetch(coleweight(STEVE))),
            "{request:?}"
        );
        let [first, second] = answers;
        assert_eq!(posts(core.handle(first, now)), []);
        assert_eq!(
            posts(core.handle(second, now)),
            [card(&[LEVEL, NO_STATS, READ, GOOD_LINE], "")]
        );
    }
}

#[test]
fn the_card_goes_out_three_seconds_after_the_request_and_each_late_answer_edits_it() {
    let (mut core, now) = connected_core_with(linked_steve(coleweight_on()));
    core.handle(line_of_request(), now);
    assert_eq!(posts(core.handle(Event::Tick, now + seconds(2))), []);
    let post = core.handle(Event::Tick, now + seconds(3));
    core.handle(posted(&post, Some(CARD)), now + seconds(3));
    assert_eq!(posts(post), [card(&[LEVEL_WAITS, COLEWEIGHT_WAITS], "")]);
    let level = fetched(profiles(STEVE), &profile(STEVE, 20_000));
    assert_eq!(
        without_player_history(core.handle(level, now + seconds(5))),
        [edited(&[LEVEL, NO_STATS, READ_LATE, COLEWEIGHT_WAITS], "")]
    );
    assert_eq!(
        core.handle(answered(coleweight(STEVE), 502, ""), now + seconds(9)),
        [edited(&[LEVEL, NO_STATS, READ_LATE, FAILED_LINE], "")]
    );
}

// The level has the same limit while Coleweight is off.
#[test]
fn a_slow_level_does_not_hold_up_the_card_either() {
    let (mut core, now) = connected_core_with(linked_steve(settings()));
    core.handle(line_of_request(), now);
    assert_eq!(posts(core.handle(Event::Tick, now + seconds(2))), []);
    assert_eq!(
        posts(core.handle(Event::Tick, now + seconds(3))),
        [card(&[LEVEL_WAITS], "")]
    );
}

#[test]
fn the_three_seconds_start_with_the_request_and_not_with_the_name() {
    let without_name = || {
        let (settings, kept) = linked_steve(officers_decide());
        (
            settings,
            Kept {
                player_names: vec![],
                ..kept
            },
        )
    };
    let mojang = || fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
    let (mut core, now) = connected_core_with(without_name());
    core.handle(line_of_request(), now);
    assert_eq!(posts(core.handle(mojang(), now + seconds(2))), []);
    let waits = [card(&[COLEWEIGHT_WAITS], "")];
    assert_eq!(posts(core.handle(Event::Tick, now + seconds(3))), waits);
    // Without the UUID, the bans cannot be checked, so there is no card before the name.
    let (mut core, now) = connected_core_with(without_name());
    core.handle(line_of_request(), now);
    assert_eq!(posts(core.handle(Event::Tick, now + seconds(4))), []);
    let named = core.handle(mojang(), now + seconds(5));
    assert_eq!(asked(&named), [coleweight(STEVE)]);
    assert_eq!(posts(named), waits);
}

#[test]
fn an_answer_before_discord_names_the_card_still_edits_it() {
    let (mut core, now) = connected_core_with(linked_steve(officers_decide()));
    core.handle(line_of_request(), now);
    let post = core.handle(Event::Tick, now + seconds(3));
    let good = fetched(coleweight(STEVE), GOOD);
    assert_eq!(core.handle(good, now + seconds(4)), []);
    assert_eq!(
        core.handle(posted(&post, Some(CARD)), now + seconds(5)),
        [edited(&[GOOD_LINE], "")]
    );
}

#[test]
fn while_coleweight_is_off_a_request_asks_nobody_and_the_card_says_nothing() {
    let (mut core, now) = connected_core_with(linked_steve(settings().with_lookups(false)));
    let request = core.handle(line_of_request(), now);
    assert_eq!(asked(&request), []);
    assert_eq!(posts(request), [card(&[], "")]);
}

#[test]
fn auto_accept_takes_a_player_at_the_minimum_place() {
    let (mut core, now) = connected_core_with(linked_steve(least_5000()));
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let request = core.handle(line_of_request(), now);
    assert_eq!(asked(&request), [coleweight(STEVE)]);
    assert!(!accepts(&request));
    let answer = fetched(coleweight(STEVE), &at_place(5_000));
    assert_eq!(
        core.handle(answer, now),
        [Action::SendInGame(format!("g accept {STEVE}"))]
    );
    let reason = "Steve is linked to <@8>, isn't banned, and meets the requirements: Coleweight place in the top 5,000 (has 5,000).";
    assert_eq!(
        core.handle(line(JOINED), now)[0],
        accept_audit("Steve", reason, 2)
    );
}

#[test]
fn auto_accept_leaves_a_player_without_the_place_to_the_officers() {
    let missed = "they're at Coleweight place 5,001, and the guild asks for the top 5,000";
    let hidden_api = "their SkyBlock API is hidden, so their Coleweight place isn't known";
    let failed = "Hybridge couldn't check the Coleweight";
    let line_5001 = "⛏️ 727.59 Coleweight (Banana), place 5,001.";
    for (label, answer, line, why) in [
        (
            "missed",
            fetched(coleweight(STEVE), &at_place(5_001)),
            line_5001,
            missed,
        ),
        (
            "hidden",
            fetched(coleweight(STEVE), &hidden()),
            HIDDEN_LINE,
            hidden_api,
        ),
        (
            "failed",
            answered(coleweight(STEVE), 502, ""),
            FAILED_LINE,
            failed,
        ),
    ] {
        let (mut core, now) = connected_core_with(linked_steve(least_5000()));
        core.handle(line_of_request(), now);
        assert_eq!(
            untagged(core.handle(answer, now)),
            [card(&[line], &not_taken(why))],
            "{label}"
        );
    }
}

#[test]
fn a_slow_answer_leaves_the_request_to_the_officers_and_accepts_nobody_later() {
    let level_200 = coleweight_on().with_auto_accept(true).with_min_level(200);
    let level = fetched(profiles(STEVE), &profile(STEVE, 20_000));
    let place = fetched(coleweight(STEVE), &at_place(100));
    let good = "⛏️ 727.59 Coleweight (Banana), place 100.";
    for (label, settings, answer, why, waits, now_there) in [
        (
            "the Coleweight",
            least_5000(),
            place,
            "the Coleweight didn't come in time",
            vec![COLEWEIGHT_WAITS],
            vec![good],
        ),
        (
            "the level",
            level_200.with_coleweight(false),
            level,
            "the SkyBlock level didn't come in time",
            vec![LEVEL_WAITS],
            vec![LEVEL, NO_STATS, "-# Updated <t:1700000006:R>."],
        ),
    ] {
        let (mut core, now) = connected_core_with(linked_steve(settings));
        core.handle(line_of_request(), now);
        assert_eq!(
            posts(core.handle(Event::Tick, now + seconds(2))),
            [],
            "{label}"
        );
        let post = core.handle(Event::Tick, now + seconds(3));
        core.handle(posted(&post, Some(CARD)), now + seconds(3));
        assert_eq!(posts(post), [card(&waits, &not_taken(why))], "{label}");
        let late = without_player_history(core.handle(answer, now + seconds(4)));
        assert_eq!(late, [edited(&now_there, &not_taken(why))], "{label}");
        let after = sends_over_time(&mut core, vec![], now + seconds(5));
        assert!(!accepts(&after), "{label}: {after:?}");
    }
}

#[test]
fn auto_accept_needs_the_level_and_the_place() {
    let both = coleweight_on()
        .with_auto_accept(true)
        .with_min_level(200)
        .with_max_coleweight_place(Some(5_000));
    let level = |experience| fetched(profiles(STEVE), &profile(STEVE, experience));
    let place = |place| fetched(coleweight(STEVE), &at_place(place));
    let (mut core, now) = connected_core_with(linked_steve(both.clone()));
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    core.handle(line_of_request(), now);
    let first = core.handle(level(20_000), now);
    assert!(!accepts(&first), "{first:?}");
    assert!(accepts(&core.handle(place(1_234), now)));
    let reason = "Steve is linked to <@8>, isn't banned, and meets the requirements: SkyBlock level 200 (has 200) and Coleweight place in the top 5,000 (has 1,234).";
    assert_eq!(
        core.handle(line(JOINED), now)[0],
        accept_audit("Steve", reason, 2)
    );
    // The level misses, and the card still waits for the Coleweight.
    let (mut core, now) = connected_core_with(linked_steve(both));
    core.handle(line_of_request(), now);
    assert_eq!(posts(core.handle(level(19_900), now)), []);
    let low = not_taken("their SkyBlock level is 199, below the minimum of 200");
    let lines = [
        "📈 SkyBlock level 199.",
        NO_STATS,
        READ,
        "⛏️ 727.59 Coleweight (Banana), place 1,234.",
    ];
    assert_eq!(
        untagged(core.handle(place(1_234), now)),
        [card(&lines, &low)]
    );
}

#[test]
fn auto_accept_without_a_minimum_place_asks_the_service_nothing_about_a_player_it_takes() {
    let settings = officers_decide().with_auto_accept(true);
    let (mut core, now) = connected_core_with(linked_steve(settings));
    let request = core.handle(line_of_request(), now);
    assert!(accepts(&request));
    assert_eq!(asked(&request), []);
}

#[test]
fn a_minimum_place_with_coleweight_off_leaves_the_request_to_the_officers() {
    let off = least_5000().with_coleweight(false);
    let (mut core, now) = connected_core_with(linked_steve(off));
    let request = core.handle(line_of_request(), now);
    assert_eq!(asked(&request), []);
    let why = "there's a minimum Coleweight place, but Coleweight is off";
    assert_eq!(posts(request), [card(&[], &not_taken(why))]);
}

#[test]
fn an_admin_sets_the_minimum_place_on_the_joining_page() {
    let (mut core, now) = connected_core_with(linked_steve(least_5000()));
    core.handle(
        member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let set = core.handle(
        panel_press("text:joining.max_coleweight_place", &["17000"], "b1"),
        now,
    );
    assert_eq!(
        super::setting_entries::audits(&set),
        ["Minimum Coleweight place · Members › Joining\n**Before** · 5,000\n**After** · 17,000"]
    );
    core.handle(line_of_request(), now);
    let answer = fetched(coleweight(STEVE), &at_place(16_999));
    assert!(accepts(&core.handle(answer, now)));
}
