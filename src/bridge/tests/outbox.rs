use super::head_emojis::{head, listed, uploaded};
use super::roles::{EVENTS, bot_role_at, read_members, role};
use super::*;

const UPLOADED: u64 = 5001;

fn posts_and_alerts(actions: Vec<Action>) -> Vec<Action> {
    (actions.into_iter())
        .filter(|action| {
            matches!(
                action,
                Action::PostCard { .. }
                    | Action::PostChat(_)
                    | Action::Post {
                        post: Post::Chat(_),
                        ..
                    }
                    | Action::Alert { .. }
            )
        })
        .collect()
}

// Steve's login notice in this channel waits for the upload of his head.
fn core_with_held_notice(channel: NonZeroU64) -> (Core, Instant) {
    let (mut core, now) = ready_core_with((
        settings()
            .with_login_notices(LoginNotices::On)
            .with_guild_channel(Some(channel)),
        seen_members(&[(STEVE, "Steve", 1_600_000_000)]),
    ));
    core.handle(listed(&[]), now);
    let joined = core.handle(line("Guild > Steve joined."), now);
    assert_eq!(posts_and_alerts(joined), []);
    (core, now)
}

fn notice(channel: NonZeroU64) -> Action {
    let head = head(STEVE, UPLOADED);
    card_to(channel, login_card(&head, "Steve", "joined.", GREEN))
}

// The role sync queue holds 256 jobs, and only a finished job makes room in it.
#[test]
fn a_new_role_sync_with_nothing_that_the_bot_may_change_takes_no_place_in_the_queue() {
    let links = (1..=300)
        .map(|n| super::player_links::link(1000 + n, &format!("p{n}")))
        .collect();
    let (mut core, now) = core_with_bot_access((
        settings().with_verified_role(Some(role(EVENTS))),
        Kept {
            links,
            ..Kept::default()
        },
    ));
    core.handle(bot_role_at(1, &[(EVENTS, 5)]), now);
    let syncs = |actions: Vec<Action>| -> Vec<Action> {
        (actions.into_iter())
            .filter(|action| matches!(action, Action::SyncRoles { .. }))
            .collect()
    };
    assert_eq!(syncs(read_members(&mut core, now)), []);
    // The bot's role moves up, which starts a sync run with its first member.
    assert_eq!(
        syncs(core.handle(bot_role_at(20, &[(EVENTS, 5)]), now)).len(),
        1
    );
}

// An alert names no channel until the core gives it the log channel.
#[test]
fn an_alert_waits_behind_a_held_post_in_the_log_channel() {
    let (mut core, now) = core_with_held_notice(LOG_CHANNEL);
    let problem = core.handle(Event::Problem("The proxy is slow.".into()), now);
    assert_eq!(posts_and_alerts(problem), []);
    assert_eq!(
        posts_and_alerts(core.handle(uploaded(STEVE, Some(UPLOADED)), now)),
        [
            notice(LOG_CHANNEL),
            alert(AlertKind::Problem, "The proxy is slow.", RED)
        ]
    );
}

#[test]
fn a_held_post_leaves_the_posts_to_other_channels_alone() {
    let (mut core, now) = core_with_held_notice(GUILD_CHANNEL);
    let problem = core.handle(Event::Problem("The proxy is slow.".into()), now);
    assert_eq!(
        posts_and_alerts(problem),
        [alert(AlertKind::Problem, "The proxy is slow.", RED)]
    );
}

// Discord refuses a file from a bot without Attach Files, and the large head is a file.
#[test]
fn a_held_post_goes_without_the_large_head_when_the_bot_loses_attach_files() {
    for (granted, large) in [(true, Some(CardHead::Thumbnail(STEVE))), (false, None)] {
        let (mut core, now) = ready_core_with(
            settings()
                .with_chat_look(ChatLook::Card)
                .with_card_head(HeadSize::Large),
        );
        let said = core.handle(line("Guild > Steve: hi all"), now);
        assert_eq!(posts_and_alerts(said), [], "{granted}");
        core.handle(
            in_guild_channel(&[(ChannelPermission::AttachFiles, granted)]),
            now,
        );
        let found = fetched(
            Fetch::UuidOfName("steve".into()),
            super::player_links::MOJANG_STEVE,
        );
        let posted = posts_and_alerts(core.handle(found, now));
        assert!(
            matches!(
                &posted[..],
                [Action::Post { post: Post::Chat(ChatPost { lines: RelayedLines::Card(card), .. }), .. }]
                    if card.head == large && card.sections[1] == "hi all"
            ),
            "{granted}: {posted:?}"
        );
    }
}
