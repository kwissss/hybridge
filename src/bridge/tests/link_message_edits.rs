// When the link message shows Check my progress, and with which text.
use super::account_leaves::LEFT;
use super::auto_rank_runs::{logged_in, logged_in_with};
use super::auto_ranks::{ranked_list, rule};
use super::feature_permissions::channels;
use super::game_lines::GUILD_MASTER;
use super::link_message::{
    HEADING, LINK_CHANNEL, at, both_channels, link_button, link_only, post_in, posts, saved,
    with_channel,
};
use super::next_ranks::{member_start, start};
use super::own_permissions::NO_PERMISSIONS;
use super::panel::{member_press, panel_press};
use super::player_links::id;
use super::*;

const MEMBERS: &str = "Press **Link my account** to link your Minecraft account to Discord.\n\nPress **Check my progress** to see what the guild asks for. If you're in the guild, you see what you need for the next rank. If you already have everything for that rank, you get it right away.";
const REQUIREMENTS: &str = "Press **Link my account** to link your Minecraft account to Discord.\n\nPress **Check my progress** to see what the guild asks for.";

fn with_progress(text: &str) -> Card {
    let progress = Button {
        id: "link-message:rank".into(),
        label: "Check my progress",
        ..link_button()
    };
    Card {
        sections: vec![HEADING.into(), text.into()],
        buttons: vec![link_button(), progress],
        ..link_only()
    }
}

// While automatic ranks can run.
fn with_next_rank() -> Card {
    with_progress(MEMBERS)
}

// While they can't, and the guild has a requirement.
fn with_requirements() -> Card {
    with_progress(REQUIREMENTS)
}

fn edit(card: Card) -> Action {
    Action::EditMessage {
        message: at(90),
        card,
        enabled: true,
        pings: Vec::new(),
    }
}

// The cards that the link message gets.
fn edits(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(
            |action| matches!(action, Action::EditMessage { message, .. } if *message == at(90)),
        )
        .collect()
}

// The link message is up from before the start, and automatic ranks are on.
fn with_ranks() -> (Settings, Kept) {
    let (settings, kept) = start(vec![member_start(), rule("Elite", None, Some(200), None)]);
    (
        settings.with_link_channel(Some(id(LINK_CHANNEL))),
        Kept {
            link_message: Some(at(90)),
            ..kept
        },
    )
}

fn toggle_ranks(core: &mut Core, token: &str, now: Instant) -> Vec<Action> {
    core.handle(panel_press("toggle:auto_ranks.enabled", &[], token), now)
}

#[test]
fn the_progress_button_goes_and_comes_back_with_automatic_ranks() {
    let (mut core, now, _) = logged_in(with_ranks());
    core.handle(both_channels(), now);
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    let off = toggle_ranks(&mut core, "b1", now);
    assert_eq!(edits(&off), [&edit(link_only())]);
    let on = toggle_ranks(&mut core, "b2", now);
    assert_eq!(edits(&on), [&edit(with_next_rank())]);
}

#[test]
fn the_link_message_gets_one_edit_after_each_start() {
    let off = with_channel();
    let (on, _) = with_ranks();
    let without_key = on.clone().with_lookups(false);
    let asks = on.clone().with_min_level(200);
    let asks_without_key = asks.clone().with_lookups(false);
    for (settings, card) in [
        (on, with_next_rank()),
        (off, link_only()),
        (without_key, link_only()),
        (asks, with_next_rank()),
        (asks_without_key, with_requirements()),
    ] {
        let mut core = core_from((settings, with_ranks().1));
        let now = Instant::now();
        // The edit waits until Discord tells that the bot can post in the channel.
        let mut early = core.handle(Event::Tick, now);
        early.extend(core.handle(channels(&[(LINK_CHANNEL, false)]), now));
        early.extend(core.handle(Event::Tick, now));
        assert_eq!(edits(&early), Vec::<&Action>::new());
        let mut started = core.handle(both_channels(), now);
        started.extend(core.handle(Event::Tick, now));
        assert_eq!(edits(&started), [&edit(card)]);
        assert_eq!(posts(&started), 0, "{started:?}");
    }
}

// An admin sets a minimum on the Joining page.
fn set_minimum(core: &mut Core, setting: &str, value: &str, now: Instant) -> Vec<Action> {
    let open = member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    core.handle(panel_press(setting, &[value], "b1"), now)
}

#[test]
fn the_first_requirement_brings_the_progress_button_and_the_last_one_takes_it() {
    const LEVEL: &str = "text:joining.min_level";
    const PLACE: &str = "text:joining.max_coleweight_place";
    let (settings, kept) = with_ranks();
    let (mut core, now, _) = logged_in((settings.with_auto_ranks(false), kept));
    core.handle(both_channels(), now);
    let none = Vec::<&Action>::new();
    let brings = edit(with_requirements());
    let takes = edit(link_only());
    for (setting, value, expected) in [
        (LEVEL, "200", vec![&brings]),
        (PLACE, "5000", none.clone()),
        (LEVEL, "0", none.clone()),
        (PLACE, "off", vec![&takes]),
        (PLACE, "5000", vec![&brings]),
        (LEVEL, "200", none.clone()),
        (PLACE, "off", none),
        (LEVEL, "0", vec![&takes]),
    ] {
        let actions = set_minimum(&mut core, setting, value, now);
        assert_eq!(edits(&actions), expected, "{setting} {value}");
    }
}

#[test]
fn the_sentences_about_the_next_rank_follow_automatic_ranks_in_a_guild_with_a_requirement() {
    let (settings, kept) = with_ranks();
    let (mut core, now, _) = logged_in((settings.with_min_level(200), kept));
    core.handle(both_channels(), now);
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    let off = toggle_ranks(&mut core, "b1", now);
    assert_eq!(edits(&off), [&edit(with_requirements())]);
    let on = toggle_ranks(&mut core, "b2", now);
    assert_eq!(edits(&on), [&edit(with_next_rank())]);
    let less = set_minimum(&mut core, "text:joining.min_level", "0", now);
    assert_eq!(edits(&less), Vec::<&Action>::new());
}

#[test]
fn a_bridge_account_that_leaves_the_guild_changes_nothing_on_the_message() {
    let (mut core, now, _) = logged_in(with_ranks());
    core.handle(both_channels(), now);
    let left = core.handle(line(LEFT), now);
    assert_eq!(edits(&left), Vec::<&Action>::new());
}

#[test]
fn a_change_without_access_to_the_channel_shows_once_the_access_is_back() {
    let (mut core, now, _) = logged_in(with_ranks());
    core.handle(both_channels(), now);
    core.handle(channels(&[(LINK_CHANNEL, false)]), now);
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    let off = toggle_ranks(&mut core, "b1", now);
    assert_eq!(edits(&off), Vec::<&Action>::new());
    let granted = core.handle(both_channels(), now);
    assert_eq!(edits(&granted), [&edit(link_only())]);
}

#[test]
fn the_progress_button_follows_the_permission_in_the_game_and_not_the_connection() {
    let (mut core, now, _) = logged_in_with(with_ranks(), &[], ranked_list());
    // A permission that the bridge has not read yet counts as granted.
    let shown = core.handle(both_channels(), now);
    assert_eq!(edits(&shown), [&edit(with_next_rank())]);
    let lost = core.handle(Event::Disconnected(Side::Minecraft), now);
    assert_eq!(edits(&lost), Vec::<&Action>::new());

    let (mut core, now, _) = logged_in_with(with_ranks(), &NO_PERMISSIONS, ranked_list());
    let shown = core.handle(both_channels(), now);
    assert_eq!(edits(&shown), [&edit(link_only())]);
    let day_later = now + Duration::from_secs(86_400);
    let again = core.handle(Event::Tick, day_later);
    assert_eq!(edits(&again), [&edit(with_next_rank())]);

    let (settings, kept) = with_ranks();
    let start = (settings.with_min_level(200), kept);
    let (mut core, now, _) = logged_in_with(start, &NO_PERMISSIONS, ranked_list());
    let shown = core.handle(both_channels(), now);
    assert_eq!(edits(&shown), [&edit(with_requirements())]);
    let again = core.handle(Event::Tick, now + Duration::from_secs(86_400));
    assert_eq!(edits(&again), [&edit(with_next_rank())]);
}

#[test]
fn a_new_link_message_has_the_progress_button_while_automatic_ranks_run() {
    let (mut core, now, _) = logged_in_with(with_ranks(), &GUILD_MASTER, ranked_list());
    core.handle(both_channels(), now);
    let deleted = untagged(core.handle(Event::MessagesDeleted(vec![id(90)]), now));
    assert_eq!(
        deleted,
        [saved(None), post_in(LINK_CHANNEL, with_next_rank())]
    );
}

#[test]
fn a_change_before_discord_names_the_message_shows_once_the_id_comes() {
    let (mut core, now, _) = logged_in(with_ranks());
    core.handle(both_channels(), now);
    let deleted = core.handle(Event::MessagesDeleted(vec![id(90)]), now);
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    toggle_ranks(&mut core, "b1", now);
    // Discord gives the new message the same place in the test, so its edits count the same.
    let named = core.handle(posted(&deleted, Some(at(90))), now);
    assert_eq!(named, [saved(Some(at(90))), edit(link_only())]);
}

// A delete that the bot cannot see brings no event, and only the failed edit shows it.
fn assert_one_edit_for_each_return(goes: impl Fn() -> Event) {
    let (settings, kept) = with_ranks();
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..kept
    };
    let (mut core, now, _) = logged_in((settings, kept));
    core.handle(both_channels(), now);
    for _ in 0..2 {
        let mut gone = core.handle(goes(), now);
        gone.extend(core.handle(Event::Tick, now));
        assert_eq!(edits(&gone), Vec::<&Action>::new());
        let mut back = core.handle(both_channels(), now);
        back.extend(core.handle(Event::Tick, now));
        back.extend(core.handle(both_channels(), now));
        assert_eq!(edits(&back), [&edit(with_next_rank())]);
    }
    let deleted = untagged(core.handle(Event::MessagesDeleted(vec![id(90)]), now));
    assert_eq!(
        deleted,
        [saved(None), post_in(LINK_CHANNEL, with_next_rank())]
    );
}

#[test]
fn a_link_message_gets_one_edit_each_time_the_bot_gets_its_channel_back() {
    assert_one_edit_for_each_return(|| channels(&[(LINK_CHANNEL, false)]));
}

#[test]
fn a_link_message_gets_one_edit_each_time_the_bot_comes_back_to_the_server() {
    assert_one_edit_for_each_return(|| Event::RemovedFromServer(SERVER));
}
