use super::head_emojis::{head, listed, uploaded};
use super::*;

const BLANK: u64 = 950;
const UPLOADED: u64 = 5001;

// The card look, the app's emojis listed with Alex's head only, and the blank mark up. The
// player directory knows Steve and Alex.
fn blank_core() -> (Core, Instant) {
    blank_core_with(settings())
}

fn blank_core_with(settings: Settings) -> (Core, Instant) {
    let seen = seen_members(&[
        (STEVE, "Steve", 1_600_000_000),
        (ALEX, "Alex", 1_600_000_000),
    ]);
    let (mut core, now) = ready_core_with((settings.with_chat_look(ChatLook::Card), seen));
    core.handle(listed(&[(ALEX.as_str(), 78)]), now);
    let blank = Event::MarkUploaded {
        mark: Mark::Blank,
        emoji: NonZeroU64::new(BLANK),
    };
    core.handle(blank, now);
    (core, now)
}

fn says(player: &str, text: &str) -> Event {
    line(&format!("Guild > {player}: {text}"))
}

fn chat_card(first: String, text: &str) -> Card {
    Card {
        color: Some(GRAY),
        spaced: true,
        sections: vec![first, text.into()],
        ..notification("", GRAY)
    }
}

fn blank_card(player: &str, text: &str) -> Card {
    chat_card(format!("<:blank:{BLANK}>\u{2002}**{player}**"), text)
}

fn chat(card: Card) -> ChatPost {
    ChatPost {
        channel: GUILD_CHANNEL,
        lines: RelayedLines::Card(card),
        relayed: vec![Relayed {
            chat: Chat::Guild,
            messages: 1,
        }],
    }
}

fn upload(uuid: PlayerUuid) -> Action {
    Action::UploadHeadEmoji {
        uuid,
        name: uuid.as_str().into(),
        replaces: None,
        current_art: None,
    }
}

fn message(id: u64) -> MessageRef {
    MessageRef {
        channel: GUILD_CHANNEL,
        message: NonZeroU64::new(id).unwrap(),
    }
}

#[test]
fn a_post_whose_head_is_uploading_goes_out_at_once_with_the_blank_emoji() {
    let (mut core, now) = blank_core();
    assert_eq!(
        untagged(without_last_seen(core.handle(says("Steve", "hi"), now))),
        [
            upload(STEVE),
            untagged_post(Post::Chat(chat(blank_card("Steve", "hi")))),
        ]
    );
}

#[test]
fn a_later_post_to_the_channel_is_not_held_behind_a_blank_mark() {
    let (mut core, now) = blank_core();
    core.handle(says("Steve", "hi"), now);
    let alex = chat_card(format!("{}**Alex**", head(ALEX, 78)), "hello");
    assert_eq!(
        without_last_seen(core.handle(says("Alex", "hello"), now)),
        [Action::PostChat(chat(alex))]
    );
}

#[test]
fn the_upload_edits_the_head_into_each_blank_post_once() {
    let (mut core, now) = blank_core();
    let first = core.handle(says("Steve", "hi"), now);
    let second = core.handle(says("Steve", "again"), now);
    assert_eq!(core.handle(posted(&first, Some(message(601))), now), []);
    assert_eq!(core.handle(posted(&second, Some(message(602))), now), []);
    let edit = |id, text| Action::EditMessage {
        message: message(id),
        card: chat_card(format!("{}**Steve**", head(STEVE, UPLOADED)), text),
        enabled: true,
    };
    assert_eq!(
        without_saves(core.handle(uploaded(STEVE, Some(UPLOADED)), now)),
        [edit(601, "hi"), edit(602, "again")]
    );
}

#[test]
fn a_failed_upload_leaves_the_blank_post_as_it_is() {
    let (mut core, now) = blank_core();
    let post = core.handle(says("Steve", "hi"), now);
    core.handle(posted(&post, Some(message(601))), now);
    assert_eq!(without_saves(core.handle(uploaded(STEVE, None), now)), []);
}

#[test]
fn an_upload_that_answers_before_discord_names_the_message_edits_the_post_then() {
    let (mut core, now) = blank_core();
    let post = core.handle(says("Steve", "hi"), now);
    core.handle(uploaded(STEVE, Some(UPLOADED)), now);
    assert_eq!(
        without_saves(core.handle(posted(&post, Some(message(601))), now)),
        [Action::EditMessage {
            message: message(601),
            card: chat_card(format!("{}**Steve**", head(STEVE, UPLOADED)), "hi"),
            enabled: true,
        }]
    );
}

#[test]
fn a_notification_whose_head_is_uploading_goes_out_at_once_with_the_blank_emoji() {
    let (mut core, now) = blank_core();
    core.handle(says("Steve", "hi"), now);
    let joined = core.handle(line("[VIP] Steve joined the guild!"), now);
    let text = format!("### <:blank:{BLANK}>\u{2002}👋 [VIP] Steve joined the guild!");
    let card = Card {
        sections: vec![text],
        ..notification("", GREEN)
    };
    assert_eq!(
        untagged(without_last_seen(joined)),
        [untagged_post(Post::Card {
            channel: GUILD_CHANNEL,
            card,
        })]
    );
}

#[test]
fn without_the_blank_mark_a_post_waits_for_its_head() {
    let seen = seen_members(&[(STEVE, "Steve", 1_600_000_000)]);
    let (mut core, now) = ready_core_with((settings().with_chat_look(ChatLook::Card), seen));
    core.handle(listed(&[]), now);
    assert_eq!(
        without_last_seen(core.handle(says("Steve", "hi"), now)),
        [upload(STEVE)]
    );
}

// Each player's newest login notice deletes the one before, so the notice is a tagged post.
fn latest_core() -> (Core, Instant) {
    let (mut core, now) = blank_core_with(settings().with_login_notices(LoginNotices::Latest));
    core.handle(line("Guild > Alex joined."), now);
    (core, now)
}

fn login_card(head: &str, text: &str, color: u32) -> Card {
    Card {
        sections: vec![format!("{head}**{text}**")],
        ..notification("", color)
    }
}

#[test]
fn a_login_notice_whose_head_is_uploading_goes_out_at_once_and_gets_one_edit() {
    let (mut core, now) = latest_core();
    let blank = format!("<:blank:{BLANK}>\u{2002}");
    let login = without_last_seen(core.handle(line("Guild > Steve joined."), now));
    let named = posted(&login, Some(message(601)));
    assert_eq!(
        untagged(login),
        [
            upload(STEVE),
            untagged_post(Post::Card {
                channel: GUILD_CHANNEL,
                card: login_card(&blank, "Steve joined.", GREEN),
            }),
        ]
    );
    assert_eq!(core.handle(named, now), []);
    assert_eq!(
        without_saves(core.handle(uploaded(STEVE, Some(UPLOADED)), now)),
        [Action::EditMessage {
            message: message(601),
            card: login_card(&head(STEVE, UPLOADED), "Steve joined.", GREEN),
            enabled: true,
        }]
    );
    assert_eq!(core.handle(Event::Tick, now), []);
}

#[test]
fn a_chat_post_does_not_wait_behind_a_login_notice_whose_head_is_uploading() {
    let (mut core, now) = latest_core();
    core.handle(line("Guild > Steve joined."), now);
    let alex = chat_card(format!("{}**Alex**", head(ALEX, 78)), "hello");
    assert_eq!(
        without_last_seen(core.handle(says("Alex", "hello"), now)),
        [Action::PostChat(chat(alex))]
    );
}

#[test]
fn a_login_notice_that_a_newer_one_replaced_gets_no_head() {
    let (mut core, now) = latest_core();
    let login = core.handle(line("Guild > Steve joined."), now);
    core.handle(posted(&login, Some(message(601))), now);
    let logout = core.handle(line("Guild > Steve left."), now);
    core.handle(posted(&logout, Some(message(602))), now);
    assert_eq!(
        without_saves(core.handle(uploaded(STEVE, Some(UPLOADED)), now)),
        [Action::EditMessage {
            message: message(602),
            card: login_card(&head(STEVE, UPLOADED), "Steve left.", RED),
            enabled: true,
        }]
    );
}

#[test]
fn a_replaced_login_notice_that_discord_names_after_the_upload_is_only_deleted() {
    let (mut core, now) = latest_core();
    let login = core.handle(line("Guild > Steve joined."), now);
    core.handle(line("Guild > Steve left."), now);
    core.handle(uploaded(STEVE, Some(UPLOADED)), now);
    assert_eq!(
        core.handle(posted(&login, Some(message(601))), now),
        [Action::DeleteMessage {
            message: message(601)
        }]
    );
}
