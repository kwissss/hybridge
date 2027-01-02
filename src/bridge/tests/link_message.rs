use super::feature_permissions::{channels, page};
use super::panel::{member_press, panel_of, panel_press, text};
use super::player_links::id;
use super::*;

pub(super) const LINK_CHANNEL: u64 = 80;
const NEXT_CHANNEL: u64 = 81;

pub(super) fn at(message: u64) -> MessageRef {
    MessageRef {
        channel: id(LINK_CHANNEL),
        message: id(message),
    }
}

pub(super) const HEADING: &str = "## 🔗 Link your account";
const LINK_ONLY: &str = "Press **Link my account** to link your Minecraft account to Discord.";
const CLOSED: &str = "## 🔗 Link your account\nThis message is closed. Run /link instead.";

fn button(id: &str, label: &'static str) -> Button {
    Button {
        id: id.into(),
        label,
        kind: ButtonKind::Grey,
        emoji: None,
        disabled: false,
    }
}

fn card(color: u32, sections: &[&str], buttons: Vec<Button>) -> Card {
    Card {
        footnote: None,
        spaced: false,
        undivided_buttons: false,
        color: Some(color),
        head: None,
        waits: None,
        sections: sections.iter().map(|section| section.to_string()).collect(),
        buttons,
    }
}

pub(super) fn link_button() -> Button {
    button("link-message:link", "Link my account")
}

pub(super) fn link_only() -> Card {
    card(GREEN, &[HEADING, LINK_ONLY], vec![link_button()])
}

pub(super) fn post_in(channel: u64, card: Card) -> Action {
    untagged_post(Post::Card {
        channel: id(channel),
        card,
    })
}

pub(super) fn saved(message: Option<MessageRef>) -> Action {
    Action::Save(Part::LinkMessage(message))
}

fn closes(message: MessageRef) -> Action {
    Action::EditMessage {
        message,
        card: card(RED, &[CLOSED], vec![link_button()]),
        enabled: false,
        pings: Vec::new(),
    }
}

pub(super) fn kept_message() -> Kept {
    Kept {
        link_message: Some(at(90)),
        ..Kept::default()
    }
}

pub(super) fn with_channel() -> Settings {
    settings().with_link_channel(Some(id(LINK_CHANNEL)))
}

pub(super) fn both_channels() -> Event {
    channels(&[(LINK_CHANNEL, true), (NEXT_CHANNEL, true)])
}

fn open_roles(core: &mut Core, now: Instant) {
    let open = member_press("open:roles", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
}

fn set_channel(core: &mut Core, channel: &[&str], button: &str, now: Instant) -> Vec<Action> {
    core.handle(
        panel_press("set:discord.link_channel", channel, button),
        now,
    )
}

pub(super) fn posts(actions: &[Action]) -> usize {
    let posts = |action: &&Action| matches!(action, Action::Post { .. });
    actions.iter().filter(posts).count()
}

#[test]
fn a_link_channel_gets_the_message_and_a_new_one_moves_it() {
    let (mut core, now) = ready_core();
    core.handle(both_channels(), now);
    open_roles(&mut core, now);
    let first = set_channel(&mut core, &["80"], "b1", now);
    let named = core.handle(posted(&first, Some(at(90))), now);
    let first = untagged(first);
    assert!(
        first.contains(&post_in(LINK_CHANNEL, link_only())),
        "{first:?}"
    );
    assert_eq!(named, [saved(Some(at(90)))]);
    let moved = untagged(set_channel(&mut core, &["81"], "b2", now));
    assert!(moved.contains(&closes(at(90))), "{moved:?}");
    assert!(moved.contains(&saved(None)), "{moved:?}");
    assert!(
        moved.contains(&post_in(NEXT_CHANNEL, link_only())),
        "{moved:?}"
    );
}

#[test]
fn an_empty_link_channel_closes_the_message() {
    let (mut core, now) = ready_core_with((with_channel(), kept_message()));
    core.handle(both_channels(), now);
    open_roles(&mut core, now);
    let closed = set_channel(&mut core, &[], "b1", now);
    assert!(closed.contains(&closes(at(90))), "{closed:?}");
    assert!(closed.contains(&saved(None)), "{closed:?}");
    assert_eq!(posts(&closed), 0, "{closed:?}");
}

#[test]
fn a_channel_that_goes_before_discord_names_the_message_closes_it_then() {
    let (mut core, now) = ready_core();
    core.handle(both_channels(), now);
    open_roles(&mut core, now);
    let first = set_channel(&mut core, &["80"], "b1", now);
    set_channel(&mut core, &[], "b2", now);
    assert_eq!(
        core.handle(posted(&first, Some(at(90))), now),
        [closes(at(90))]
    );
}

#[test]
fn a_deleted_link_message_comes_back() {
    let (mut core, now) = ready_core_with((with_channel(), kept_message()));
    core.handle(both_channels(), now);
    let deleted = core.handle(Event::MessagesDeleted(vec![id(90)]), now);
    let next = posted(&deleted, Some(at(91)));
    assert_eq!(
        untagged(deleted),
        [saved(None), post_in(LINK_CHANNEL, link_only())]
    );
    assert_eq!(core.handle(next, now), [saved(Some(at(91)))]);
}

#[test]
fn a_restart_keeps_the_link_message_and_posts_a_missing_one() {
    for (kept, expected) in [(kept_message(), 0), (Kept::default(), 1)] {
        let mut core = core_from((with_channel(), kept));
        let now = Instant::now();
        // Before Discord tells what the bot may do, no post leaves.
        let mut started = core.handle(Event::Tick, now);
        assert_eq!(posts(&started), 0, "{started:?}");
        started.extend(core.handle(both_channels(), now));
        started.extend(core.handle(Event::Tick, now));
        assert_eq!(posts(&started), expected, "{started:?}");
    }
}

#[test]
fn a_link_channel_that_changed_while_the_bridge_was_off_moves_the_message() {
    let settings = settings().with_link_channel(Some(id(NEXT_CHANNEL)));
    let mut core = core_from((settings, kept_message()));
    let now = Instant::now();
    let mut started = core.handle(Event::Tick, now);
    started.extend(core.handle(both_channels(), now));
    let started = untagged(started);
    assert!(started.contains(&closes(at(90))), "{started:?}");
    assert!(
        started.contains(&post_in(NEXT_CHANNEL, link_only())),
        "{started:?}"
    );
}

#[test]
fn a_link_channel_without_access_shows_disabled_and_gets_the_message_with_the_access() {
    let (mut core, now) = ready_core();
    core.handle(channels(&[(LINK_CHANNEL, false)]), now);
    open_roles(&mut core, now);
    let actions = set_channel(&mut core, &["80"], "b1", now);
    assert_eq!(posts(&actions), 0, "{actions:?}");
    let line = "> ⚠️ **The link message is off** until the bot can view and post in <#80>.";
    assert!(text(panel_of(&actions)).contains(line), "{actions:?}");
    assert!(page(&mut core, "roles", now).contains(line));
    let granted = untagged(core.handle(both_channels(), now));
    assert!(
        granted.contains(&post_in(LINK_CHANNEL, link_only())),
        "{granted:?}"
    );
    assert!(!page(&mut core, "roles", now).contains(line));
}

#[test]
fn access_that_comes_back_leaves_the_link_message_in_place() {
    let (mut core, now) = ready_core_with((with_channel(), kept_message()));
    core.handle(both_channels(), now);
    let mut actions = core.handle(channels(&[(LINK_CHANNEL, false)]), now);
    actions.extend(core.handle(both_channels(), now));
    assert_eq!(posts(&actions), 0, "{actions:?}");
    assert!(!actions.contains(&saved(None)), "{actions:?}");
}

#[test]
fn a_move_to_another_server_closes_the_link_message_and_clears_its_channel() {
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..kept_message()
    };
    let (mut core, now) = ready_core_with((with_channel(), kept));
    core.handle(both_channels(), now);
    let open = member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    core.handle(panel_press("area:bridge_topic", &[], "b1"), now);
    core.handle(panel_press("move:server", &[], "b2"), now);
    let moved = core.handle(panel_press("confirm_move:server", &[], "b3"), now);
    assert!(
        moved.contains(&Action::Save(Part::BridgeServer(None))),
        "control: {moved:?}"
    );
    assert!(moved.contains(&closes(at(90))), "{moved:?}");
    assert!(moved.contains(&saved(None)), "{moved:?}");
    assert_eq!(posts(&moved), 0, "{moved:?}");
}

#[test]
fn a_link_message_that_cannot_be_posted_alerts() {
    let mut core = core_from(with_channel());
    let now = Instant::now();
    core.handle(Event::Tick, now);
    let post = core.handle(both_channels(), now);
    assert_eq!(
        core.handle(posted(&post, None), now),
        [alert(
            AlertKind::LinkMessageNotPosted,
            "Hybridge could not post the link message in <#80>. Check that the bot can view and post in that channel.",
            RED
        )]
    );
}

#[test]
fn a_link_message_without_an_id_alerts_that_it_cannot_change() {
    let mut core = core_from(with_channel());
    let now = Instant::now();
    core.handle(Event::Tick, now);
    let post = core.handle(both_channels(), now);
    assert_eq!(
        core.handle(Event::PostedWithoutId(tag_of(&post)), now),
        [alert(
            AlertKind::LinkMessageWithoutId,
            "The link message in <#80> is up, but Hybridge can't update it. You can delete it, because a new one comes at the next restart.",
            YELLOW
        )]
    );
}

// Discord refuses an edit on a server that the bot left.
#[test]
fn config_on_another_server_after_a_removal_forgets_the_link_message_without_an_edit() {
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..kept_message()
    };
    let (mut core, now) = ready_core_with((with_channel(), kept));
    core.handle(both_channels(), now);
    core.handle(Event::RemovedFromServer(SERVER), now);
    let config = super::discord_servers::manager_on(OTHER_SERVER, "t1");
    let taken = core.handle(config, now);
    assert!(taken.contains(&saved(None)), "{taken:?}");
    let edits = |action: &Action| matches!(action, Action::EditMessage { .. });
    assert!(!taken.iter().any(edits), "{taken:?}");
}
