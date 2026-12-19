use super::auto_links::MOJANG_STEVE;
use super::*;

const UPLOADED: u64 = 5001;

// A head emoji, an en space, and then the bold name.
pub(super) fn head(uuid: PlayerUuid, id: u64) -> String {
    format!("<:{uuid}:{id}>\u{2002}")
}

pub(super) fn listed(heads: &[(&str, u64)]) -> Event {
    let emojis = heads.iter().map(|(name, id)| HeadEmoji {
        name: (*name).into(),
        id: NonZeroU64::new(*id).unwrap(),
    });
    Event::HeadEmojis(Some(emojis.collect()))
}

fn uploaded(uuid: PlayerUuid, emoji: Option<u64>) -> Event {
    Event::HeadEmojiUploaded {
        uuid,
        emoji: emoji.map(|id| NonZeroU64::new(id).unwrap()),
    }
}

fn upload(uuid: PlayerUuid, replaces: Option<u64>) -> Action {
    Action::UploadHeadEmoji {
        uuid,
        replaces: replaces.map(|id| NonZeroU64::new(id).unwrap()),
    }
}

// Each login notice posts, and the player directory knows Steve and Alex.
fn heads_core(heads: &[(&str, u64)]) -> (Core, Instant) {
    let start = (
        settings().with_login_notices(LoginNotices::On),
        seen_members(&[
            (STEVE, "Steve", 1_600_000_000),
            (ALEX, "Alex", 1_600_000_000),
        ]),
    );
    let (mut core, now) = ready_core_with(start);
    core.handle(listed(heads), now);
    (core, now)
}

fn joined(player: &str) -> Event {
    line(&format!("Guild > {player} joined."))
}

fn joined_card(head: &str, player: &str) -> Action {
    card_to(
        GUILD_CHANNEL,
        notification_text(&format!("{head}**{player} joined.**")),
    )
}

fn notification_text(section: &str) -> Card {
    Card {
        sections: vec![section.into()],
        ..notification("", GREEN)
    }
}

fn handle(core: &mut Core, event: Event, now: Instant) -> Vec<Action> {
    without_last_seen(core.handle(event, now))
}

#[test]
fn a_notice_shows_the_players_head_emoji_before_the_bold_name() {
    let (mut core, now) = heads_core(&[(STEVE.as_str(), 77)]);
    assert_eq!(
        handle(&mut core, joined("Steve"), now),
        [joined_card(&head(STEVE, 77), "Steve")]
    );
}

#[test]
fn a_heading_keeps_its_marks_before_the_head() {
    let (mut core, now) = heads_core(&[(STEVE.as_str(), 77)]);
    let actions = handle(&mut core, line("[VIP] Steve joined the guild!"), now);
    let expected = format!("### {}👋 [VIP] Steve joined the guild!", head(STEVE, 77));
    assert_eq!(
        actions,
        [card_to(GUILD_CHANNEL, notification_text(&expected))]
    );
}

#[test]
fn a_new_head_is_uploaded_once_and_the_first_notice_waits_for_it() {
    let (mut core, now) = heads_core(&[]);
    assert_eq!(
        handle(&mut core, joined("Steve"), now),
        [upload(STEVE, None)]
    );
    let later = now + Duration::from_millis(300);
    assert_eq!(
        handle(&mut core, uploaded(STEVE, Some(UPLOADED)), later),
        [joined_card(&head(STEVE, UPLOADED), "Steve")]
    );
    assert_eq!(
        handle(&mut core, joined("Steve"), later),
        [joined_card(&head(STEVE, UPLOADED), "Steve")]
    );
}

#[test]
fn after_a_failed_upload_the_player_goes_without_a_head_until_the_next_start() {
    let (mut core, now) = heads_core(&[]);
    handle(&mut core, joined("Steve"), now);
    assert_eq!(
        handle(&mut core, uploaded(STEVE, None), now),
        [joined_card("", "Steve")]
    );
    assert_eq!(
        handle(&mut core, joined("Steve"), now),
        [joined_card("", "Steve")]
    );
}

#[test]
fn a_notice_goes_without_the_head_when_the_upload_takes_5_seconds() {
    let (mut core, now) = heads_core(&[]);
    handle(&mut core, joined("Steve"), now);
    let early = now + Duration::from_millis(4900);
    assert_eq!(handle(&mut core, Event::Tick, early), []);
    let late = now + Duration::from_secs(5);
    assert_eq!(
        handle(&mut core, Event::Tick, late),
        [joined_card("", "Steve")]
    );
}

#[test]
fn a_later_post_to_the_channel_waits_behind_a_notice_that_waits() {
    let (mut core, now) = heads_core(&[(ALEX.as_str(), 78)]);
    handle(&mut core, joined("Steve"), now);
    assert_eq!(handle(&mut core, joined("Alex"), now), []);
    assert_eq!(
        handle(&mut core, uploaded(STEVE, Some(UPLOADED)), now),
        [
            joined_card(&head(STEVE, UPLOADED), "Steve"),
            joined_card(&head(ALEX, 78), "Alex"),
        ]
    );
}

#[test]
fn a_stop_posts_the_waiting_notice_without_the_head() {
    let (mut core, now) = heads_core(&[]);
    handle(&mut core, joined("Steve"), now);
    let actions = handle(&mut core, Event::ShuttingDown, now);
    assert_eq!(
        actions.first(),
        Some(&joined_card("", "Steve")),
        "{actions:?}"
    );
}

// The app owns 2000 emojis: Alex's and Bob's heads, and 1998 others, which stay.
#[test]
fn at_the_limit_the_least_recently_used_head_makes_room() {
    let others: Vec<String> = (0..1998).map(|n| format!("logo{n}")).collect();
    let mut emojis: Vec<(&str, u64)> = others
        .iter()
        .enumerate()
        .map(|(n, name)| (name.as_str(), 1000 + n as u64))
        .collect();
    emojis.extend([(ALEX.as_str(), 1), (BOB.as_str(), 2)]);
    let (mut core, now) = heads_core(&emojis);
    handle(&mut core, joined("Alex"), now);
    assert_eq!(
        handle(&mut core, joined("Steve"), now + Duration::from_secs(1)),
        [upload(STEVE, Some(2))]
    );
}

#[test]
fn a_player_whom_the_directory_does_not_know_waits_for_the_uuid() {
    let (mut core, now) = ready_core_with(settings().with_login_notices(LoginNotices::On));
    core.handle(listed(&[]), now);
    let actions = core.handle(joined("Steve"), now);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{actions:?}"
    );
    assert_eq!(without_last_seen(actions), []);
    let found = fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
    assert_eq!(handle(&mut core, found, now), [upload(STEVE, None)]);
    assert_eq!(
        handle(&mut core, uploaded(STEVE, Some(UPLOADED)), now),
        [joined_card(&head(STEVE, UPLOADED), "Steve")]
    );
}

#[test]
fn the_card_look_shows_the_head_before_the_name() {
    let mut core = core_from((
        settings()
            .with_chat_look(ChatLook::Card)
            .with_chat_time(true),
        seen_members(&[(STEVE, "Steve", 1_600_000_000)]),
    ));
    core.handle(listed(&[(STEVE.as_str(), 77)]), Instant::now());
    let actions = relay(&mut core, line("Guild > Steve [Member]: hi all"));
    let expected = Card {
        color: Some(GRAY),
        spaced: true,
        sections: vec![
            format!("{}**Steve**", head(STEVE, 77)),
            "hi all".into(),
            "-# <t:1700000000:t>".into(),
        ],
        ..notification("", GRAY)
    };
    assert_eq!(
        actions,
        [Action::PostChat(ChatPost {
            channel: GUILD_CHANNEL,
            lines: RelayedLines::Card(expected),
            relayed: vec![Relayed {
                chat: Chat::Guild,
                messages: 1,
            }],
        })]
    );
}

#[test]
fn a_notice_of_a_player_whom_mojang_cannot_name_goes_without_the_head() {
    let (mut core, now) = ready_core_with(settings().with_login_notices(LoginNotices::On));
    core.handle(listed(&[]), now);
    assert_eq!(handle(&mut core, joined("Steve"), now), []);
    assert_eq!(
        handle(&mut core, no_player("steve"), now),
        [joined_card("", "Steve")]
    );
}

#[test]
fn a_notice_goes_without_the_head_when_mojang_takes_5_seconds() {
    let (mut core, now) = ready_core_with(settings().with_login_notices(LoginNotices::On));
    core.handle(listed(&[]), now);
    handle(&mut core, joined("Steve"), now);
    let early = now + Duration::from_millis(4900);
    assert_eq!(handle(&mut core, Event::Tick, early), []);
    let late = now + Duration::from_secs(5);
    assert_eq!(
        handle(&mut core, Event::Tick, late),
        [joined_card("", "Steve")]
    );
    let found = fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
    assert_eq!(handle(&mut core, found, late), []);
}
