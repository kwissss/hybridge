use super::hypixel_news::{card, fetches, posts_and_lines};
use super::*;

const HOUR: Duration = Duration::from_secs(3600);
// Wed, 16 Dec 2026 00:43:02 UTC, when the thread of the first entry was posted.
const POSTED: u64 = 1_797_381_782;
const DECEMBER_15: &str = "[December 15] SkyBlock Patch Notes";
const DECEMBER_15_DATE: &str = "Wed, 16 Dec 2026 00:43:02 +0000";

// An entry of the feed as XenForo writes it. The text of a thread can show markup of its own.
fn entry(title: &str, number: &str, date: &str) -> String {
    format!(
        r#"    <item>
      <title>{title}</title>
      <pubDate>{date}</pubDate>
      <link>https://hypixel.net/threads/some-thread.{number}/</link>
      <guid isPermaLink="false">urn:xenforo:thread:{number}</guid>
      <category domain="https://hypixel.net/forums/skyblock-patch-notes.158/"><![CDATA[SkyBlock Patch Notes]]></category>
      <content:encoded><![CDATA[<div><item><title>Fake</title></item></div>]]></content:encoded>
    </item>
"#
    )
}

fn feed(entries: &[String]) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:content="http://purl.org/rss/1.0/modules/content/">
  <channel>
    <title>SkyBlock Patch Notes</title>
    <pubDate>Sat, 02 Jan 2027 01:01:10 +0000</pubDate>
{}  </channel>
</rss>"#,
        entries.concat()
    )
}

fn december_15() -> String {
    entry(DECEMBER_15, "6182349", DECEMBER_15_DATE)
}

fn read(core: &mut Core, entries: &[String], now: Instant) -> Vec<Action> {
    core.handle(fetched(Fetch::PatchNotes, &feed(entries)), now)
}

fn failed_read() -> Event {
    Event::Fetched(Fetched {
        fetch: Fetch::PatchNotes,
        result: Err("timed out".into()),
    })
}

// The bridge starts this long after the thread of December 15 was posted.
fn starting(since: Duration) -> Settings {
    settings()
        .with_patch_notes(true)
        .with_wall_start(unix_time(POSTED) + since)
}

fn kept(at: Option<SystemTime>) -> Kept {
    Kept {
        last_patch_notes: at,
        ..Kept::default()
    }
}

// A core that handled an older thread, 3 hours after the one of December 15.
fn core_after_older() -> (Core, Instant) {
    settled_core_with((starting(HOUR * 3), kept(Some(unix_time(POSTED - 86_400)))))
}

fn stored(actions: &[Action]) -> Vec<Option<SystemTime>> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Save(Part::LastPatchNotes(at)) => Some(*at),
            _ => None,
        })
        .collect()
}

fn notes_card(title: &str, number: u64) -> Action {
    card(
        GREEN,
        &format!(
            "### {title}\n-# Hypixel forum · [View the thread](https://hypixel.net/threads/{number}/)"
        ),
    )
}

fn notes_line(title: &str, number: u64) -> Action {
    gc(&format!("{title} https://hypixel.net/threads/{number}/"))
}

fn december_15_posts() -> Vec<Action> {
    vec![
        notes_card(DECEMBER_15, 6_182_349),
        notes_line(DECEMBER_15, 6_182_349),
    ]
}

// The line in the game for a new thread with this title, without the `gc`.
fn line_for(title: &str) -> String {
    let (mut core, now) = core_after_older();
    let actions = read(&mut core, &[entry(title, "6182349", DECEMBER_15_DATE)], now);
    let sent = sends_over_time(&mut core, actions, now);
    let [Action::SendInGame(line)] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    line.strip_prefix("gc ").unwrap().into()
}

#[test]
fn the_first_read_ever_stores_the_latest_thread_and_posts_nothing() {
    let (mut core, now) = settled_core_with(starting(HOUR));
    let older = entry(
        "[December 7th] SkyBlock Patch Notes",
        "6178301",
        "Tue, 08 Dec 2026 00:11:43 +0000",
    );
    let actions = read(&mut core, &[december_15(), older], now);
    assert_eq!(stored(&actions), [Some(unix_time(POSTED))]);
    assert_eq!(posts_and_lines(&mut core, actions, now), vec![]);
}

#[test]
fn a_new_thread_posts_once_in_guild_chat_and_on_discord() {
    let (mut core, now) = core_after_older();
    let actions = read(&mut core, &[december_15()], now);
    assert_eq!(stored(&actions), [Some(unix_time(POSTED))]);
    // A stop between the two must not post the thread twice.
    let save = actions.iter().position(|a| matches!(a, Action::Save(_)));
    let post = (actions.iter()).position(|a| matches!(a, Action::PostCard { .. }));
    assert!(save < post && save.is_some(), "{actions:?}");
    assert_eq!(
        posts_and_lines(&mut core, actions, now),
        december_15_posts()
    );

    let now = now + Duration::from_secs(300);
    let actions = read(&mut core, &[december_15()], now);
    assert_eq!(stored(&actions), []);
    assert_eq!(posts_and_lines(&mut core, actions, now), vec![]);
}

// The feed has the newest thread first, and a later thread can have a lower number.
#[test]
fn two_new_threads_post_in_the_order_of_their_dates() {
    let (mut core, now) = core_after_older();
    let later = entry(
        "[December 16] Ghost Visitors + Bug Fixes",
        "6181000",
        "Wed, 16 Dec 2026 02:00:00 +0000",
    );
    let actions = read(&mut core, &[later, december_15()], now);
    // 4,618 seconds after the thread of December 15.
    assert_eq!(stored(&actions), [Some(unix_time(POSTED + 4_618))]);
    let second = "[December 16] Ghost Visitors + Bug Fixes";
    assert_eq!(
        posts_and_lines(&mut core, actions, now),
        vec![
            notes_card(DECEMBER_15, 6_182_349),
            notes_card(second, 6_181_000),
            notes_line(DECEMBER_15, 6_182_349),
            notes_line(second, 6_181_000),
        ]
    );
}

#[test]
fn a_new_thread_with_a_lower_number_than_the_last_one_posts() {
    let (mut core, now) = core_after_older();
    read(&mut core, &[december_15()], now);
    let later = entry("Hotfix", "6181000", "Wed, 16 Dec 2026 02:00:00 +0000");
    let now = now + Duration::from_secs(300);
    let actions = read(&mut core, &[later, december_15()], now);
    let seen = posts_and_lines(&mut core, actions, now);
    assert!(seen.contains(&notes_card("Hotfix", 6_181_000)), "{seen:?}");
    assert!(
        !seen.contains(&notes_card(DECEMBER_15, 6_182_349)),
        "{seen:?}"
    );
}

#[test]
fn a_changed_title_posts_nothing() {
    let (mut core, now) = core_after_older();
    read(&mut core, &[december_15()], now);
    let changed = entry("[December 15] Hotfixes", "6182349", DECEMBER_15_DATE);
    let now = now + Duration::from_secs(300);
    let actions = read(&mut core, &[changed], now);
    assert_eq!(stored(&actions), []);
    assert_eq!(posts_and_lines(&mut core, actions, now), vec![]);
}

#[test]
fn a_restart_without_a_new_thread_posts_nothing() {
    let (mut core, now) = settled_core_with((starting(HOUR), kept(Some(unix_time(POSTED)))));
    let actions = read(&mut core, &[december_15()], now);
    assert_eq!(stored(&actions), []);
    assert_eq!(posts_and_lines(&mut core, actions, now), vec![]);
}

#[test]
fn after_a_restart_only_a_thread_of_the_last_day_posts() {
    for (age, expected) in [
        (HOUR * 3, december_15_posts()),
        (HOUR * 23, december_15_posts()),
        (HOUR * 24, vec![]),
        (HOUR * 48, vec![]),
    ] {
        let older = kept(Some(unix_time(POSTED - 86_400)));
        let (mut core, now) = settled_core_with((starting(age), older));
        let actions = read(&mut core, &[december_15()], now);
        assert_eq!(stored(&actions), [Some(unix_time(POSTED))], "{age:?}");
        assert_eq!(
            posts_and_lines(&mut core, actions, now),
            expected,
            "{age:?}"
        );
    }
}

fn press_switch(core: &mut Core, interaction: &str, now: Instant) {
    let press = super::panel::panel_press("toggle:hypixel_news.patch_notes", &[], interaction);
    core.handle(press, now);
    core.handle(Event::Tick, now);
}

fn open_news_page(core: &mut Core, token: &str, now: Instant) {
    let open = super::panel::member_press("open:news", &[], &[ADMIN_ROLE], false, token);
    core.handle(open, now);
}

// The setting is off for five days, and then a read finds a thread of this age.
#[test]
fn after_days_with_the_setting_off_only_a_thread_of_the_last_day_posts() {
    let days_off = HOUR * 24 * 5;
    for (age, expected) in [(HOUR * 3, december_15_posts()), (HOUR * 48, vec![])] {
        let settings = settings()
            .with_patch_notes(true)
            .with_wall_start(unix_time(POSTED) + age - days_off);
        let older = kept(Some(unix_time(POSTED - 86_400 * 30)));
        let (mut core, now) = settled_core_with((settings, older));
        // The read at the start, which would hold back the next one while it runs.
        core.handle(failed_read(), now);
        open_news_page(&mut core, "t1", now);
        press_switch(&mut core, "b1", now);
        let later = now + days_off;
        open_news_page(&mut core, "t2", later);
        press_switch(&mut core, "b2", later);
        let later = later + Duration::from_secs(300);
        let on = core.handle(Event::Tick, later);
        assert!(fetches(&on).contains(&&Fetch::PatchNotes), "{on:?}");
        let actions = read(&mut core, &[december_15()], later);
        assert_eq!(stored(&actions), [Some(unix_time(POSTED))], "{age:?}");
        assert_eq!(
            posts_and_lines(&mut core, actions, later),
            expected,
            "{age:?}"
        );
    }
}

#[test]
fn an_answer_after_the_setting_was_turned_off_does_nothing() {
    for turned_off in [false, true] {
        let (mut core, now) = core_after_older();
        open_news_page(&mut core, "t1", now);
        if turned_off {
            press_switch(&mut core, "b1", now);
        }
        let actions = read(&mut core, &[december_15()], now);
        let (saves, posts) = if turned_off {
            (vec![], vec![])
        } else {
            (vec![Some(unix_time(POSTED))], december_15_posts())
        };
        assert_eq!(stored(&actions), saves, "{turned_off}");
        assert_eq!(posts_and_lines(&mut core, actions, now), posts);
    }
}

#[test]
fn a_failed_read_posts_nothing_keeps_the_time_and_warns_from_the_third_in_a_row() {
    let good = feed(&[december_15()]);
    let no_entry = feed(&[]);
    let undated = feed(&[entry(DECEMBER_15, "6182349", "yesterday")]);
    let page = "<html><title>Just a moment</title></html>";
    for (name, status, body) in [
        ("no answer", None, ""),
        ("throttled", Some(429), good.as_str()),
        ("down", Some(503), good.as_str()),
        ("no feed", Some(200), page),
        ("empty", Some(200), ""),
        ("no entry", Some(200), no_entry.as_str()),
        ("no date", Some(200), undated.as_str()),
    ] {
        let (mut core, now) = core_after_older();
        let fail_three_times = |core: &mut Core| {
            for warns in [false, false, true] {
                let event = status.map_or_else(failed_read, |status| {
                    fetched_with_limit(Fetch::PatchNotes, status, body, None)
                });
                // The adapter logs the error of a request that got no answer.
                let logged = status.is_some() || warns;
                let expected: Vec<Action> = logged
                    .then_some(Action::LogUnreadPatchNotes { status, warns })
                    .into_iter()
                    .collect();
                assert_eq!(core.handle(event, now), expected, "{name}");
            }
        };
        fail_three_times(&mut core);
        // The kept time did not change, so the thread is still new.
        let actions = read(&mut core, &[december_15()], now);
        assert_eq!(
            posts_and_lines(&mut core, actions, now),
            december_15_posts(),
            "{name}"
        );
        // A good read starts the count again.
        fail_three_times(&mut core);
    }
}

#[test]
fn failures_of_different_kinds_count_together() {
    let (mut core, now) = core_after_older();
    core.handle(failed_read(), now);
    core.handle(fetched(Fetch::PatchNotes, "<html>"), now);
    assert_eq!(
        core.handle(failed_read(), now),
        [Action::LogUnreadPatchNotes {
            status: None,
            warns: true
        }]
    );
}

#[test]
fn an_entry_without_a_title_a_number_or_a_date_is_skipped() {
    let date = "Wed, 16 Dec 2026 02:00:00 +0000";
    for (name, broken) in [
        ("no title", entry("", "6182400", date)),
        ("no number", entry("Broken", "latest", date)),
        ("another address", entry("Broken", "1/../../evil", date)),
        ("no date", entry("Broken", "6182400", "")),
        (
            "no such day",
            entry("Broken", "6182400", "Wed, 32 Dec 2026 02:00:00 +0000"),
        ),
        (
            "no such month",
            entry("Broken", "6182400", "Wed, 16 Dez 2026 02:00:00 +0000"),
        ),
        (
            "no zone",
            entry("Broken", "6182400", "Wed, 16 Dec 2026 02:00:00"),
        ),
        ("cut off", "<item><title>Broken</title>".into()),
    ] {
        let (mut core, now) = core_after_older();
        // At the end, because nothing follows an entry that is cut off.
        let actions = read(&mut core, &[december_15(), broken], now);
        assert_eq!(stored(&actions), [Some(unix_time(POSTED))], "{name}");
        assert_eq!(
            posts_and_lines(&mut core, actions, now),
            december_15_posts(),
            "{name}"
        );
    }
}

#[test]
fn a_date_with_another_offset_gives_the_same_time() {
    for date in [
        "Tue, 15 Dec 2026 19:43:02 -0500",
        "Wed, 16 Dec 2026 06:13:02 +0530",
    ] {
        let (mut core, now) = core_after_older();
        let actions = read(&mut core, &[entry(DECEMBER_15, "6182349", date)], now);
        assert_eq!(stored(&actions), [Some(unix_time(POSTED))], "{date}");
    }
}

#[test]
fn without_a_guild_channel_that_works_only_the_game_gets_the_thread() {
    let older = || kept(Some(unix_time(POSTED - 86_400)));
    let closed = || {
        bot_access(BotAccess {
            channels: [(GUILD_CHANNEL, false)].into(),
            ..BotAccess::default()
        })
    };
    for (name, channel, access) in [
        ("no channel", None, None),
        ("no access", Some(GUILD_CHANNEL), Some(closed())),
    ] {
        let settings = starting(HOUR * 3).with_guild_channel(channel);
        let (mut core, now) = settled_core_with((settings, older()));
        if let Some(access) = access {
            core.handle(access, now);
        }
        let actions = read(&mut core, &[december_15()], now);
        assert_eq!(stored(&actions), [Some(unix_time(POSTED))], "{name}");
        assert_eq!(
            posts_and_lines(&mut core, actions, now),
            [notes_line(DECEMBER_15, 6_182_349)],
            "{name}"
        );
        let mut later = core.handle(bot_access(BotAccess::default()), now);
        later.extend(core.handle(Event::Tick, now + HOUR));
        assert!(
            !(later.iter()).any(|action| matches!(action, Action::PostCard { .. })),
            "{name}: {later:?}"
        );
    }
}

#[test]
fn each_of_patch_notes_and_skyblock_updates_works_without_the_other() {
    let version = r#"{"version": "0.28.1", "lastUpdated": 1797381782000}"#;
    for (patch_notes, updates) in [(true, false), (false, true)] {
        let settings = starting(HOUR)
            .with_patch_notes(patch_notes)
            .with_skyblock_updates(updates);
        let older = Kept {
            skyblock_version: Some("0.28.0".into()),
            ..kept(Some(unix_time(POSTED - 86_400)))
        };
        let mut starting = core_from((settings.clone(), Kept::default()));
        let asked = starting.handle(Event::Tick, Instant::now());
        let (source, expected) = if patch_notes {
            (Fetch::PatchNotes, december_15_posts())
        } else {
            let posts = vec![
                card(
                    GREEN,
                    "SkyBlock was updated to **0.28.1**. Servers may restart.",
                ),
                gc("SkyBlock was updated to 0.28.1. Servers may restart."),
            ];
            (Fetch::SkyBlockVersion, posts)
        };
        assert_eq!(fetches(&asked), [&source]);
        let (mut core, now) = settled_core_with((settings, older));
        let mut actions = read(&mut core, &[december_15()], now);
        actions.extend(core.handle(fetched(Fetch::SkyBlockVersion, version), now));
        assert_eq!(posts_and_lines(&mut core, actions, now), expected);
    }
}

#[test]
fn a_title_with_markdown_or_a_mention_shows_as_typed() {
    for (title, on_discord, in_game) in [
        ("**Big** patch", r"\*\*Big\*\* patch", "**Big** patch"),
        (
            "&lt;@123&gt; &amp; @everyone",
            r"\<\@123> & \@everyone",
            "<@123> & @everyone",
        ),
        (
            "Taylor&#039;s &#x42;undle",
            "Taylor's Bundle",
            "Taylor's Bundle",
        ),
        (
            "<![CDATA[Foraging & <b>]]>",
            r"Foraging & \<b>",
            "Foraging & <b>",
        ),
        // An escaped entity is text, and so is one that the bridge does not know.
        (
            "&amp;lt; &nbsp; AT&T;",
            "&lt; &nbsp; AT&T;",
            "&lt; &nbsp; AT&T;",
        ),
        ("\n  Two\n  lines ", "Two lines", "Two lines"),
    ] {
        let (mut core, now) = core_after_older();
        let actions = read(&mut core, &[entry(title, "6182349", DECEMBER_15_DATE)], now);
        assert_eq!(
            posts_and_lines(&mut core, actions, now),
            [
                notes_card(on_discord, 6_182_349),
                notes_line(in_game, 6_182_349)
            ]
        );
    }
}

#[test]
fn the_line_in_the_game_has_only_the_link_of_the_thread() {
    let link = "https://hypixel.net/threads/6182349/";
    for (title, line) in [
        ("See https://example.com/a now", format!("See now {link}")),
        ("See www.example.com now", format!("See now {link}")),
        ("https://example.com/a", link.to_string()),
        (
            "SkyBlock: Patch: Notes",
            format!("SkyBlock - Patch - Notes {link}"),
        ),
        ("SkyBlock Patch:", format!("SkyBlock Patch - {link}")),
    ] {
        assert_eq!(line_for(title), line);
    }
}

// Guild chat has room for 252 bytes. 172 letters, the 3 bytes of the "…", a space, and the 36 bytes
// of the link are 212 bytes and 210 characters. The ending of a second try is a space and 0.18 of
// the characters in dots, rounded up, and one more: 40 bytes.
#[test]
fn a_long_title_is_shortened_before_the_link() {
    let (mut core, now) = core_after_older();
    let long = "a".repeat(400);
    let actions = read(&mut core, &[entry(&long, "6182349", DECEMBER_15_DATE)], now);
    let first = format!("{}… https://hypixel.net/threads/6182349/", "a".repeat(172));
    assert_eq!(sends(actions), [gc(&first)]);
    // Hypixel refuses the line as a repeat, and the second try ends with dots.
    let now = now + Duration::from_secs(1);
    let refused = core.handle(line(REPEAT), now);
    let again = sends_over_time(&mut core, refused, now);
    assert_eq!(again, [gc(&format!("{first} {}", ".".repeat(39)))]);
}
