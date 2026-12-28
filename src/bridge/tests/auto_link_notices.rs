use super::auto_links::{HYPIXEL_PLAYER, core_with_auto_link, found, link, press};
use super::link_notice_buttons::notice_button;
use super::*;

pub(super) const NOTICE: &str = "### Link\nYou're now linked to **PolarBlunk**, because their Hypixel profile names your Discord account. Not you? Press Unlink.";

const REPLY: MessageRef = MessageRef {
    channel: GUILD_CHANNEL,
    message: NonZeroU64::new(1001).unwrap(),
};

#[test]
fn the_member_hears_about_the_auto_link_once_when_they_next_speak() {
    let (mut core, now) = core_with_auto_link();
    let notice = Action::LinkNotice {
        link: link(9, "PolarBlunk"),
        panel: Panel {
            color: GREEN,
            blocks: vec![
                Block::Text(NOTICE.into()),
                Block::Buttons(vec![
                    notice_button("keep", "Keep link", Style::Success),
                    notice_button("unlink", "Unlink", Style::Secondary),
                ]),
            ],
        },
        // Everyone in the channel sees it, so it names neither the player nor the reason.
        channel_panel: Panel {
            color: GREEN,
            blocks: vec![
                Block::Text("<@9>, I have a note for you about your Minecraft account.".into()),
                Block::Buttons(vec![notice_button("show", "Show", Style::Primary)]),
            ],
        },
        // The test messages come from server 77.
        below: Some(
            "-# Sent because of your message in https://discord.com/channels/77/42/1000".into(),
        ),
        dm: true,
        channel: GUILD_CHANNEL,
        message: Some(MESSAGE_ID),
    };
    let first = without_sends(core.handle(discord("Alice", "hi"), now));
    assert!(first.contains(&notice), "{first:?}");
    assert!(
        first.contains(&Action::Save(Part::LinkNotices(Vec::new()))),
        "{first:?}"
    );
    let second = without_sends(core.handle(discord("Alice", "hi again"), now));
    assert!(!second.contains(&notice), "{second:?}");
}

#[test]
fn a_link_removed_before_the_member_speaks_gets_no_notice() {
    let (mut core, now) = core_with_auto_link();
    core.handle(slash("unlink", 9, "t1"), now);
    let actions = without_sends(core.handle(discord("Alice", "hi"), now));
    assert!(
        actions.contains(&Action::Save(Part::LinkNotices(Vec::new()))),
        "{actions:?}"
    );
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::LinkNotice { .. })),
        "{actions:?}"
    );
}

#[test]
fn only_the_auto_linked_member_can_use_the_notice_button() {
    let (mut core, now) = core_with_auto_link();
    assert_eq!(
        core.handle(press("unlink:9", 8), now),
        [reply(
            "b1",
            answer(
                "Unlink",
                "This button is for <@9>. Run /unlink to remove your own link.",
                RED
            ),
            true
        )]
    );
    let actions = core.handle(press("unlink:9", 9), now);
    assert!(
        actions.contains(&Action::Save(Part::Links(Vec::new()))),
        "{actions:?}"
    );
}

#[test]
fn a_second_auto_link_replaces_the_unheard_notice() {
    let (mut core, now) = core_with_auto_link();
    core.handle(slash("unlink", 9, "t1"), now);
    // Steve's profile names kwis. too, so the next check links the member to Steve.
    core.handle(fetched(Fetch::Player(STEVE), HYPIXEL_PLAYER), now);
    let linked = core.handle(found("kwis.", Some(9)), now);
    assert!(
        linked.contains(&Action::Save(Part::LinkNotices(vec![link(9, "Steve")]))),
        "{linked:?}"
    );
}

#[test]
fn a_muted_member_still_hears_about_the_auto_link() {
    let (mut core, now) = core_with_auto_link();
    core.handle(line("[MVP++] Boss has muted [MVP+] PolarBlunk for 1h"), now);
    let actions = core.handle(discord("Alice", "hi"), now);
    assert!(actions.contains(&rejected(MESSAGE_ID)), "{actions:?}");
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::LinkNotice { .. })),
        "{actions:?}"
    );
}

#[test]
fn a_notice_that_discord_refused_waits_for_the_next_message() {
    let (mut core, now) = core_with_auto_link();
    core.handle(discord("Alice", "hi"), now);
    assert_eq!(
        core.handle(
            Event::DirectMessageFailed {
                link: link(9, "PolarBlunk"),
                refused: false,
                reply: PostOutcome::Failed,
            },
            now
        ),
        [Action::Save(Part::LinkNotices(vec![link(9, "PolarBlunk")]))]
    );
    let again = core.handle(discord("Alice", "hi again"), now);
    assert!(
        again
            .iter()
            .any(|action| matches!(action, Action::LinkNotice { .. })),
        "{again:?}"
    );
}

#[test]
fn a_refused_notice_about_a_replaced_link_is_not_kept() {
    let (mut core, now) = core_with_auto_link();
    core.handle(discord("Alice", "hi"), now);
    // An admin linked the member to Steve while Discord refused the notice.
    core.handle(forcelink_steve(), now);
    assert_eq!(
        core.handle(
            Event::DirectMessageFailed {
                link: link(9, "PolarBlunk"),
                refused: false,
                reply: PostOutcome::Failed,
            },
            now
        ),
        []
    );
}

pub(super) fn forcelink_steve() -> Event {
    let mut event = slash_with_roles("forcelink", 3, "t9", &[ADMIN_ROLE]);
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec!["9".into(), "Steve".into()];
    }
    event
}

pub(super) fn notice_dm_and_message(actions: &[Action]) -> Option<(bool, Option<NonZeroU64>)> {
    actions.iter().find_map(|action| match action {
        Action::LinkNotice { dm, message, .. } => Some((*dm, *message)),
        _ => None,
    })
}

// Discord refuses each DM to a member who takes none from the bot, so the next try goes to the
// channel only.
#[test]
fn a_member_whose_dms_discord_refused_hears_about_the_auto_link_in_the_channel() {
    let (mut core, now) = core_with_auto_link();
    let first = core.handle(discord("Alice", "hi"), now);
    assert_eq!(
        notice_dm_and_message(&first),
        Some((true, Some(MESSAGE_ID)))
    );
    let refused = Event::DirectMessageFailed {
        link: link(9, "PolarBlunk"),
        refused: true,
        reply: PostOutcome::Failed,
    };
    core.handle(refused, now);
    let again = core.handle(discord("Alice", "hi again"), now);
    assert_eq!(
        notice_dm_and_message(&again),
        Some((false, Some(MESSAGE_ID)))
    );
}

#[test]
fn a_refused_dm_whose_notice_reached_the_channel_sends_the_next_notice_to_the_channel() {
    let (mut core, now) = core_with_auto_link();
    core.handle(discord("Alice", "hi"), now);
    let refused = Event::DirectMessageFailed {
        link: link(9, "PolarBlunk"),
        refused: true,
        reply: PostOutcome::Message(REPLY),
    };
    assert_eq!(core.handle(refused, now), []);
    core.handle(slash("unlink", 9, "t1"), now);
    // Steve's profile names kwis. too, so the next check links the member to Steve.
    core.handle(fetched(Fetch::Player(STEVE), HYPIXEL_PLAYER), now);
    core.handle(found("kwis.", Some(9)), now);
    let again = core.handle(discord("Alice", "hi again"), now);
    assert_eq!(
        notice_dm_and_message(&again),
        Some((false, Some(MESSAGE_ID)))
    );
}

// A member can open their DMs at any time, so a refusal holds for a day only.
#[test]
fn a_day_after_discord_refused_a_dm_the_next_notice_goes_out_as_a_dm_again() {
    const DAY: Duration = Duration::from_secs(86_400);
    const SECOND: Duration = Duration::from_secs(1);
    let (mut core, now) = core_with_auto_link();
    let dm_at = |core: &mut Core, at| {
        notice_dm_and_message(&core.handle(discord("Alice", "hi"), at)).map(|(dm, _)| dm)
    };
    // Without a reply, the notice reached no one and waits for the next message.
    let failed = |refused| Event::DirectMessageFailed {
        link: link(9, "PolarBlunk"),
        refused,
        reply: PostOutcome::Failed,
    };
    assert_eq!(dm_at(&mut core, now), Some(true));
    core.handle(failed(true), now);
    assert_eq!(dm_at(&mut core, now + DAY - SECOND), Some(false));
    // The failed post in the channel is no refused DM, so the day does not start again.
    core.handle(failed(false), now + DAY - SECOND);
    assert_eq!(dm_at(&mut core, now + DAY), Some(true));
    // A second refusal starts a new day.
    core.handle(failed(true), now + DAY);
    assert_eq!(dm_at(&mut core, now + DAY + DAY - SECOND), Some(false));
}
