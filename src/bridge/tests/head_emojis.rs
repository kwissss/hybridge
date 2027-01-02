use super::player_links::MOJANG_STEVE;
use super::*;

const UPLOADED: u64 = 5001;

// The ID of a Discord emoji made at the wall clock of settings(): the milliseconds since
// Discord's epoch of 2015-01-01, 279_929_600_000, shifted left by 22 bits.
const MADE: u64 = 1_174_109_840_998_400_000;
// The ID of an emoji made a day before the wall clock of settings().
const DAY_OLD: u64 = 1_173_747_453_132_800_000;

// A number below the 22 bits of the time stands for an emoji made at the wall clock, and a full\n// ID stays as it is.
fn emoji_id(n: u64) -> NonZeroU64 {
    NonZeroU64::new(if n < 1 << 22 { MADE + n } else { n }).unwrap()
}

// A head emoji, an en space, and then the bold name.
pub(super) fn head(uuid: PlayerUuid, id: u64) -> String {
    format!("<:{uuid}:{}>\u{2002}", emoji_id(id))
}

pub(super) fn listed(heads: &[(&str, u64)]) -> Event {
    let emojis = heads.iter().map(|(name, id)| HeadEmoji {
        name: (*name).into(),
        id: emoji_id(*id),
    });
    Event::HeadEmojis(Some(emojis.collect()))
}

// The second name of Steve's head emoji: his UUID's digits 0 to f spelled as the letters g to v.
const STEVE_SECOND: &str = "ommnrqnhrolqkggkqvlkklnqpnjkuutn";
const ART: &str = "1f2e3d4c5b6a7980";
const OLD_ART: &str = "0123456789abcdef";

pub(super) fn uploaded(uuid: PlayerUuid, emoji: Option<u64>) -> Event {
    Event::HeadEmojiUploaded {
        uuid,
        upload: match emoji {
            Some(id) => HeadUpload::Uploaded {
                emoji: emoji_id(id),
                art: ART.into(),
            },
            None => HeadUpload::Failed,
        },
    }
}

fn checked(uuid: PlayerUuid, upload: HeadUpload) -> Event {
    Event::HeadEmojiUploaded { uuid, upload }
}

fn upload(uuid: PlayerUuid, replaces: Option<u64>) -> Action {
    Action::UploadHeadEmoji {
        uuid,
        name: uuid.as_str().into(),
        replaces: replaces.map(emoji_id),
        current_art: None,
    }
}

// The upload of a new face for a head emoji that the player has, under its other name.
fn upload_again(name: &str, replaces: Option<u64>, current_art: Option<&str>) -> Action {
    Action::UploadHeadEmoji {
        uuid: STEVE,
        name: name.into(),
        replaces: replaces.map(emoji_id),
        current_art: current_art.map(Into::into),
    }
}

fn delete(id: u64) -> Action {
    Action::DeleteEmoji {
        emoji: emoji_id(id),
    }
}

fn named_head(name: &str, id: u64) -> String {
    format!("<:{name}:{}>\u{2002}", emoji_id(id))
}

// Each login notice posts, and the player directory knows Steve and Alex.
fn heads_core(heads: &[(&str, u64)]) -> (Core, Instant) {
    heads_core_with(heads, Vec::new())
}

fn heads_core_with(heads: &[(&str, u64)], head_art: Vec<HeadArt>) -> (Core, Instant) {
    let seen = seen_members(&[
        (STEVE, "Steve", 1_600_000_000),
        (ALEX, "Alex", 1_600_000_000),
    ]);
    let kept = Kept { head_art, ..seen };
    let start = (settings().with_login_notices(LoginNotices::On), kept);
    let (mut core, now) = ready_core_with(start);
    core.handle(listed(heads), now);
    (core, now)
}

// The app at Discord's limit of 2000 emojis: every mark, other emojis, which stay, and these
// heads.
fn at_the_limit(heads: &[(&str, u64)]) -> (Core, Instant) {
    let others: Vec<String> = (heads.len() + Mark::ALL.len()..2000)
        .map(|n| format!("logo{n}"))
        .collect();
    let marks = Mark::ALL.iter().map(|mark| mark.name());
    let mut emojis: Vec<(&str, u64)> = marks.zip(900..).collect();
    emojis.extend(others.iter().map(String::as_str).zip(1000..));
    emojis.extend(heads);
    heads_core(&emojis)
}

fn joined(player: &str) -> Event {
    line(&format!("Guild > {player} joined."))
}

fn joined_card(head: &str, player: &str) -> Action {
    card_to(GUILD_CHANNEL, login_card(head, player, "joined.", GREEN))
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
        [
            card_to(GUILD_CHANNEL, notification_text(&expected)),
            Action::LogPlayer(PlayerLog::JoinedGuild(player_logs::steve())),
        ]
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
    let actions = handle(&mut core, Event::ShuttingDown(StopReason::Sigterm), now);
    assert_eq!(
        actions.first(),
        Some(&joined_card("", "Steve")),
        "{actions:?}"
    );
}

#[test]
fn at_the_limit_the_least_recently_used_head_makes_room() {
    let (mut core, now) = at_the_limit(&[(ALEX.as_str(), 1), (BOB.as_str(), 2)]);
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
            .with_card_head(HeadSize::Small)
            .with_chat_time(true),
        seen_members(&[(STEVE, "Steve", 1_600_000_000)]),
    ));
    core.handle(listed(&[(STEVE.as_str(), 77)]), Instant::now());
    let actions = relay(&mut core, line("Guild > Steve [Member]: hi all"));
    let expected = Card {
        color: Some(GRAY),
        spaced: true,
        undivided_buttons: false,
        sections: vec![
            format!("{}**Steve**", head(STEVE, 77)),
            "hi all".into(),
            "-# <t:1700000000:t>".into(),
        ],
        ..notification("", GRAY)
    };
    assert_eq!(
        untagged(actions),
        [untagged_post(Post::Chat(ChatPost {
            channel: GUILD_CHANNEL,
            lines: RelayedLines::Card(expected),
            pings: Vec::new(),
            relayed: vec![Relayed {
                chat: Chat::Guild,
                messages: 1,
            }],
        }))]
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

// Steve's head emoji was made a day before the wall clock, so the bridge downloads his face
// again, and the notice shows the old head. The new face goes up under the other name before the
// old emoji goes.
#[test]
fn a_head_emoji_older_than_4_hours_gets_the_new_face_before_the_old_one_goes() {
    let (mut core, now) = heads_core(&[(STEVE.as_str(), DAY_OLD)]);
    assert_eq!(
        handle(&mut core, joined("Steve"), now),
        [
            upload_again(STEVE_SECOND, None, None),
            joined_card(&head(STEVE, DAY_OLD), "Steve"),
        ]
    );
    let later = now + Duration::from_millis(300);
    assert_eq!(
        handle(&mut core, uploaded(STEVE, Some(UPLOADED)), later),
        [delete(DAY_OLD)]
    );
    assert_eq!(
        handle(&mut core, joined("Steve"), later),
        [joined_card(&named_head(STEVE_SECOND, UPLOADED), "Steve")]
    );
}

// The emoji was made at the wall clock, and the core starts 2 seconds after it.
#[test]
fn a_head_emoji_is_checked_once_it_is_4_hours_old() {
    let (mut core, now) = heads_core(&[(STEVE.as_str(), 77)]);
    let young = now + Duration::from_secs(14_397);
    assert_eq!(
        handle(&mut core, joined("Steve"), young),
        [joined_card(&head(STEVE, 77), "Steve")]
    );
    let old = now + Duration::from_secs(14_398);
    assert_eq!(
        handle(&mut core, joined("Steve"), old),
        [
            upload_again(STEVE_SECOND, None, None),
            joined_card(&head(STEVE, 77), "Steve"),
        ]
    );
}

// The face that the bridge uploaded 5 hours ago is still Steve's, so his emoji stays, and the
// next check comes 4 hours after this one.
#[test]
fn a_face_that_is_the_same_keeps_its_emoji_for_another_4_hours() {
    let art = HeadArt {
        emoji: emoji_id(DAY_OLD),
        art: OLD_ART.into(),
        checked: wall(2) - Duration::from_secs(5 * 3600),
    };
    let (mut core, now) = heads_core_with(&[(STEVE.as_str(), DAY_OLD)], vec![art]);
    assert_eq!(
        handle(&mut core, joined("Steve"), now),
        [
            upload_again(STEVE_SECOND, None, Some(OLD_ART)),
            joined_card(&head(STEVE, DAY_OLD), "Steve"),
        ]
    );
    assert_eq!(handle(&mut core, checked(STEVE, HeadUpload::Same), now), []);
    let before = now + Duration::from_secs(14_399);
    assert_eq!(
        handle(&mut core, joined("Steve"), before),
        [joined_card(&head(STEVE, DAY_OLD), "Steve")]
    );
    assert_eq!(
        handle(
            &mut core,
            joined("Steve"),
            now + Duration::from_secs(14_400)
        ),
        [
            upload_again(STEVE_SECOND, None, Some(OLD_ART)),
            joined_card(&head(STEVE, DAY_OLD), "Steve"),
        ]
    );
}

// The kept time of the last check counts, not the age of the emoji.
#[test]
fn a_head_emoji_checked_an_hour_ago_stays_as_it_is() {
    let art = HeadArt {
        emoji: emoji_id(DAY_OLD),
        art: OLD_ART.into(),
        checked: wall(2) - Duration::from_secs(3600),
    };
    let (mut core, now) = heads_core_with(&[(STEVE.as_str(), DAY_OLD)], vec![art]);
    assert_eq!(
        handle(&mut core, joined("Steve"), now),
        [joined_card(&head(STEVE, DAY_OLD), "Steve")]
    );
}

#[test]
fn the_art_and_the_time_of_a_check_are_kept() {
    let art = HeadArt {
        emoji: emoji_id(DAY_OLD),
        art: OLD_ART.into(),
        checked: wall(2) - Duration::from_secs(5 * 3600),
    };
    let (mut core, now) = heads_core_with(&[(STEVE.as_str(), DAY_OLD)], vec![art]);
    core.handle(joined("Steve"), now);
    let later = now + Duration::from_secs(1);
    let saved = |actions: Vec<Action>| {
        actions
            .into_iter()
            .filter(|action| matches!(action, Action::Save(_)))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        saved(core.handle(checked(STEVE, HeadUpload::Same), later)),
        [Action::Save(Part::HeadArt(vec![HeadArt {
            emoji: emoji_id(DAY_OLD),
            art: OLD_ART.into(),
            checked: wall(3),
        }]))]
    );
    let much_later = later + Duration::from_secs(4 * 3600);
    core.handle(joined("Steve"), much_later);
    assert_eq!(
        saved(core.handle(uploaded(STEVE, Some(UPLOADED)), much_later)),
        [Action::Save(Part::HeadArt(vec![HeadArt {
            emoji: emoji_id(UPLOADED),
            art: ART.into(),
            checked: wall(3 + 4 * 3600),
        }]))]
    );
}

// Alex's new face needs a place of its own while his old emoji stays, so Bob's head makes room.
// Steve's head then takes the place of Alex's old emoji.
#[test]
fn at_the_limit_a_head_that_is_checked_takes_the_place_of_another_head() {
    let (mut core, now) = at_the_limit(&[(ALEX.as_str(), DAY_OLD), (BOB.as_str(), 2)]);
    let alex_second = "qhugqhugqhugqhugqhugqhugqhugqhug";
    assert_eq!(
        handle(&mut core, joined("Alex"), now),
        [
            Action::UploadHeadEmoji {
                uuid: ALEX,
                name: alex_second.into(),
                replaces: Some(emoji_id(2)),
                current_art: None,
            },
            joined_card(&head(ALEX, DAY_OLD), "Alex"),
        ]
    );
    let later = now + Duration::from_secs(1);
    let alex = Event::HeadEmojiUploaded {
        uuid: ALEX,
        upload: HeadUpload::Uploaded {
            emoji: emoji_id(UPLOADED),
            art: ART.into(),
        },
    };
    assert_eq!(handle(&mut core, alex, later), [delete(DAY_OLD)]);
    assert_eq!(
        handle(&mut core, joined("Steve"), later),
        [upload(STEVE, None)]
    );
}

// Alex's face is the same, so Steve's head, which would have made room for a new one, stays.
#[test]
fn at_the_limit_a_check_that_finds_the_same_face_keeps_the_other_heads() {
    let (mut core, now) = at_the_limit(&[(ALEX.as_str(), DAY_OLD), (STEVE.as_str(), 2)]);
    handle(&mut core, joined("Alex"), now);
    let later = now + Duration::from_secs(1);
    handle(&mut core, checked(ALEX, HeadUpload::Same), later);
    assert_eq!(
        handle(&mut core, joined("Steve"), later),
        [joined_card(&head(STEVE, 2), "Steve")]
    );
}

// The old emoji stays when the new face does not go up, and the next check comes in 4 hours.
#[test]
fn after_a_failed_check_the_player_keeps_the_old_head() {
    let (mut core, now) = heads_core(&[(STEVE.as_str(), DAY_OLD)]);
    handle(&mut core, joined("Steve"), now);
    assert_eq!(handle(&mut core, uploaded(STEVE, None), now), []);
    assert_eq!(
        handle(&mut core, joined("Steve"), now),
        [joined_card(&head(STEVE, DAY_OLD), "Steve")]
    );
}

// A delete that failed after an upload leaves an emoji of each name, and the newer one has the
// player's face.
#[test]
fn of_two_head_emojis_of_a_player_the_older_one_goes_at_the_start() {
    let (settings, kept) = (
        settings().with_login_notices(LoginNotices::On),
        seen_members(&[(STEVE, "Steve", 1_600_000_000)]),
    );
    let (mut core, now) = ready_core_with((settings, kept));
    let actions = core.handle(listed(&[(STEVE.as_str(), 77), (STEVE_SECOND, 78)]), now);
    assert!(actions.contains(&delete(77)), "{actions:?}");
    assert_eq!(
        handle(&mut core, joined("Steve"), now),
        [joined_card(&named_head(STEVE_SECOND, 78), "Steve")]
    );
}

// Steve's head emoji is a day old, so his face downloads again, and no post waits for it.
#[test]
fn a_post_during_the_check_of_an_old_head_shows_the_old_head_at_once() {
    let (mut core, now) = heads_core(&[(STEVE.as_str(), DAY_OLD)]);
    let old = joined_card(&head(STEVE, DAY_OLD), "Steve");
    assert_eq!(
        handle(&mut core, joined("Steve"), now),
        [upload_again(STEVE_SECOND, None, None), old]
    );
    assert_eq!(
        handle(&mut core, joined("Steve"), now),
        [joined_card(&head(STEVE, DAY_OLD), "Steve")]
    );
}
