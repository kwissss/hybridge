use super::super::head_places::head_place;
use super::head_emojis::{head, listed, uploaded};
use super::moderation::{MUTED, officer_slash};
use super::player_links::MOJANG_STEVE;
use super::starting_cores::settled_core;
use super::*;

const BLANK: &str = "<:blank:950>";
const MUTE: &str = "[MVP+] Alex has muted [VIP] Steve for 1h";

pub(super) fn blank_uploaded() -> Event {
    Event::MarkUploaded {
        mark: Mark::Blank,
        emoji: NonZeroU64::new(950),
    }
}

fn members() -> Kept {
    seen_members(&[
        (STEVE, "Steve", 1_600_000_000),
        (ALEX, "Alex", 1_600_000_000),
        (BOB, "Bob", 1_600_000_000),
    ])
}

// The app has these heads and the blank mark.
pub(super) fn heads_core(kept: Kept, heads: &[(&str, u64)]) -> (Core, Instant) {
    let (mut core, now) = ready_core_with(kept);
    core.handle(listed(heads), now);
    core.handle(blank_uploaded(), now);
    (core, now)
}

// Inside a line, a normal space follows a head.
pub(super) fn inline(uuid: PlayerUuid, id: u64) -> String {
    head(uuid, id).replace('\u{2002}', " ")
}

pub(super) fn message(id: u64) -> MessageRef {
    MessageRef {
        channel: GUILD_CHANNEL,
        message: NonZeroU64::new(id).unwrap(),
    }
}

// The texts of the cards that go to the guild channel.
pub(super) fn shown(actions: &[Action]) -> Vec<&str> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::PostCard { channel, card }
            | Action::Post {
                post: Post::Card { channel, card },
                ..
            }
            | Action::Post {
                post:
                    Post::Chat(ChatPost {
                        channel,
                        lines: RelayedLines::Card(card),
                        ..
                    }),
                ..
            } if *channel == GUILD_CHANNEL => Some(card.sections[0].as_str()),
            _ => None,
        })
        .collect()
}

pub(super) fn edits(actions: &[Action]) -> Vec<(u64, &str)> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::EditMessage { message, card, .. } => {
                Some((message.message.get(), card.sections[0].as_str()))
            }
            _ => None,
        })
        .collect()
}

pub(super) fn uploads(actions: &[Action]) -> Vec<PlayerUuid> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::UploadHeadEmoji { uuid, .. } => Some(*uuid),
            _ => None,
        })
        .collect()
}

#[test]
fn a_mute_and_an_unmute_show_the_head_of_each_player_before_the_name() {
    let (steve, alex) = (inline(STEVE, 77), head(ALEX, 78));
    let cases = [
        (
            MUTE,
            format!("{alex}[MVP+] Alex muted {steve}**[VIP] Steve** for 1h"),
            RED,
        ),
        (
            "Alex has muted Steve for 2h 30m",
            format!("{alex}Alex muted {steve}**Steve** for 2h 30m"),
            RED,
        ),
        (
            "[MVP+] Alex has unmuted [VIP] Steve",
            format!("{alex}[MVP+] Alex unmuted {steve}**[VIP] Steve**"),
            GREEN,
        ),
        (
            "[MVP++] Old_Boss has muted [VIP] Steve for 1h",
            format!("[MVP++] Old\\_Boss muted {steve}**[VIP] Steve** for 1h"),
            RED,
        ),
    ];
    for (text, expected, color) in cases {
        let (mut core, now) = heads_core(members(), &[(STEVE.as_str(), 77), (ALEX.as_str(), 78)]);
        let card = Card {
            sections: vec![expected],
            ..notification("", color)
        };
        let actions: Vec<Action> = without_saves(core.handle(line(text), now))
            .into_iter()
            .filter(|action| matches!(action, Action::PostCard { .. } | Action::Post { .. }))
            .collect();
        assert_eq!(actions, [card_to(GUILD_CHANNEL, card)], "{text}");
    }
}

// Carl and Dave are in no list, so the bridge knows neither, and it looks up only the muted player.
#[test]
fn a_mute_looks_up_only_the_muted_player() {
    let (mut core, now) = heads_core(Kept::default(), &[(STEVE.as_str(), 77)]);
    let asked = core.handle(line("[VIP] Carl has muted [VIP] Steve for 1h"), now);
    let fetches: Vec<&Action> = (asked.iter())
        .filter(|action| matches!(action, Action::Fetch(_)))
        .collect();
    assert_eq!(fetches, [&Action::Fetch(Fetch::UuidOfName("steve".into()))]);
    assert!(shown(&asked).is_empty(), "{asked:?}");
    let found = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    let text = format!(
        "[VIP] Carl muted {}**[VIP] Steve** for 1h",
        inline(STEVE, 77)
    );
    assert_eq!(shown(&found), [text]);
}

#[test]
fn a_mute_without_heads_leaves_no_gap() {
    let (mut core, now) = heads_core(members(), &[]);
    for uuid in [STEVE, ALEX] {
        core.handle(line(MUTE), now);
        core.handle(uploaded(uuid, None), now);
    }
    let actions = core.handle(line(MUTE), now);
    assert_eq!(
        shown(&actions),
        ["[MVP+] Alex muted **[VIP] Steve** for 1h"]
    );
}

#[test]
fn a_mute_gets_one_edit_once_neither_head_is_on_the_way() {
    let blank = format!("{BLANK}\u{2002}[MVP+] Alex muted {BLANK} **[VIP] Steve** for 1h");
    let both = format!(
        "{}[MVP+] Alex muted {}**[VIP] Steve** for 1h",
        head(ALEX, 78),
        inline(STEVE, 77)
    );
    let one = format!(
        "{BLANK}\u{2002}[MVP+] Alex muted {}**[VIP] Steve** for 1h",
        inline(STEVE, 77)
    );
    let cases = [
        (Some(78), Some(77), vec![both.as_str()]),
        (None, Some(77), vec![one.as_str()]),
        (None, None, vec![]),
    ];
    for (alex, steve, expected) in cases {
        for named_last in [false, true] {
            let (mut core, now) = heads_core(members(), &[]);
            let posts = core.handle(line(MUTE), now);
            assert_eq!(uploads(&posts), [ALEX, STEVE]);
            assert_eq!(shown(&posts), [blank.as_str()]);
            let named = posted(&posts, Some(message(601)));
            let answers = [uploaded(ALEX, alex), uploaded(STEVE, steve)];
            let events: Vec<Event> = match named_last {
                false => [named].into_iter().chain(answers).collect(),
                true => answers.into_iter().chain([named]).collect(),
            };
            let mut steps: Vec<Vec<Action>> = events
                .into_iter()
                .map(|event| core.handle(event, now))
                .collect();
            let last = steps.pop().unwrap();
            let expected: Vec<(u64, &str)> = expected.iter().map(|text| (601, *text)).collect();
            assert_eq!(edits(&last), expected, "{alex:?} {steve:?}");
            for step in steps {
                assert_eq!(edits(&step), [], "{alex:?} {steve:?}");
            }
            assert_eq!(edits(&core.handle(Event::Tick, now)), []);
        }
    }
}

// Alex's head is there at the post, and his new face replaces the emoji before the edit.
#[test]
fn the_edit_shows_the_newest_emoji_of_each_head() {
    const DAY_OLD: u64 = 1_173_747_453_132_800_000;
    let (mut core, now) = heads_core(members(), &[(ALEX.as_str(), DAY_OLD)]);
    let posts = core.handle(line(MUTE), now);
    let text = format!(
        "{}[MVP+] Alex muted {BLANK} **[VIP] Steve** for 1h",
        head(ALEX, DAY_OLD)
    );
    assert_eq!(shown(&posts), [text]);
    core.handle(posted(&posts, Some(message(601))), now);
    assert_eq!(edits(&core.handle(uploaded(ALEX, Some(80)), now)), []);
    let edited = core.handle(uploaded(STEVE, Some(77)), now);
    // Alex's UUID spelled as the letters g to v.
    let newer = head(ALEX, 80).replace(ALEX.as_str(), "qhugqhugqhugqhugqhugqhugqhugqhug");
    let text = format!(
        "{newer}[MVP+] Alex muted {}**[VIP] Steve** for 1h",
        inline(STEVE, 77)
    );
    assert_eq!(edits(&edited), [(601, text.as_str())]);
}

#[test]
fn without_the_blank_mark_a_mute_goes_out_at_once_without_the_missing_heads() {
    let (mut core, now) = ready_core_with(members());
    core.handle(listed(&[(STEVE.as_str(), 77)]), now);
    let posts = core.handle(line(MUTE), now);
    assert_eq!(uploads(&posts), [ALEX]);
    let text = format!(
        "[MVP+] Alex muted {}**[VIP] Steve** for 1h",
        inline(STEVE, 77)
    );
    assert_eq!(shown(&posts), [text]);
    assert_eq!(edits(&core.handle(uploaded(ALEX, Some(78)), now)), []);
}

#[test]
fn a_late_lookup_fills_only_the_place_of_the_muted_player() {
    let knows_alex = || seen_members(&[(ALEX, "Alex", 1_600_000_000)]);
    let heads = [(STEVE.as_str(), 77), (ALEX.as_str(), 78)];
    let found = || fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
    let alex = head(ALEX, 78);
    let without = format!("{alex}[MVP+] Alex muted **[VIP] Steve** for 1h");
    let with = format!(
        "{alex}[MVP+] Alex muted {}**[VIP] Steve** for 1h",
        inline(STEVE, 77)
    );
    let cases = [
        ("found", 4900, found(), with),
        ("no player", 1000, no_player("steve"), without.clone()),
        ("no answer", 5000, Event::Tick, without),
    ];
    for (case, after, event, expected) in cases {
        let (mut core, now) = heads_core(knows_alex(), &heads);
        let held = core.handle(line(MUTE), now);
        assert!(shown(&held).is_empty(), "{case}");
        let late = now + Duration::from_millis(after);
        assert_eq!(shown(&core.handle(event, late)), [expected], "{case}");
        let again = core.handle(found(), late + Duration::from_secs(1));
        assert!(
            shown(&again).is_empty() && edits(&again).is_empty(),
            "{case}"
        );
    }
}

// The card waited 5 seconds for Steve, and Alex's head uploads only now.
#[test]
fn a_mute_without_an_answer_still_gets_the_head_of_the_officer() {
    let (mut core, now) = heads_core(seen_members(&[(ALEX, "Alex", 1_600_000_000)]), &[]);
    core.handle(line(MUTE), now);
    let late = now + Duration::from_secs(5);
    let posts = core.handle(Event::Tick, late);
    assert_eq!(
        shown(&posts),
        [format!(
            "{BLANK}\u{2002}[MVP+] Alex muted **[VIP] Steve** for 1h"
        )]
    );
    core.handle(posted(&posts, Some(message(601))), late);
    let text = format!("{}[MVP+] Alex muted **[VIP] Steve** for 1h", head(ALEX, 78));
    assert_eq!(
        edits(&core.handle(uploaded(ALEX, Some(78)), late)),
        [(601, text.as_str())]
    );
}

// The Discord name holds the words of a mute of Bob, whose head the bridge has.
#[test]
fn an_officer_on_discord_stands_in_place_of_the_bridge_account_without_a_head() {
    let name = "x has muted [VIP] Bob for 9h";
    for (display_name, label) in [
        ("Alice", "Alice (Discord)"),
        (name, &format!("{name} (Discord)")),
    ] {
        let (mut core, now) = ranked_core_with(ranked_kept());
        core.handle(listed(&[(STEVE.as_str(), 77), (BOB.as_str(), 79)]), now);
        core.handle(blank_uploaded(), now);
        let mut slash = officer_slash("mute", &["Steve", "1h"], "t1");
        if let Event::SlashCommand(slash) = &mut slash {
            slash.author.display_name = display_name.into();
        }
        core.handle(slash, now);
        let actions = core.handle(line(MUTED), now);
        let text = format!("{label} muted {}**[VIP] Steve** for 1h", inline(STEVE, 77));
        assert_eq!(shown(&actions), [text]);
    }
}

// The words of a mute without a length, and with a name that no player can have.
#[test]
fn a_line_that_the_bridge_cannot_take_apart_shows_as_it_came() {
    let (mut core, now) = heads_core(members(), &[(STEVE.as_str(), 77), (ALEX.as_str(), 78)]);
    let steve = head(STEVE, 77);
    for (text, head) in [
        ("[MVP+] Alex has muted [VIP] Steve for now", steve.as_str()),
        ("[MVP+] Alex has muted [VIP] Steve", &steve),
        ("The old Alex has muted [VIP] Steve for 1h", &steve),
        ("[MVP+] Alex has muted some-one for 1h", ""),
    ] {
        let actions = core.handle(line(text), now);
        assert_eq!(shown(&actions), [format!("{head}**{text}**")], "{text}");
    }
}

#[test]
fn a_mute_during_a_stop_takes_only_the_heads_that_are_there() {
    let kept = || seen_members(&[(ALEX, "Alex", 1_600_000_000)]);
    for (heads, alex) in [
        (vec![], String::new()),
        (vec![(ALEX.as_str(), 78)], head(ALEX, 78)),
    ] {
        let (mut core, now) = heads_core(kept(), &heads);
        core.handle(line(MUTE), now);
        let stop = core.handle(Event::ShuttingDown(StopReason::Sigterm), now);
        let text = format!("{alex}[MVP+] Alex muted **[VIP] Steve** for 1h");
        assert_eq!(shown(&stop)[0], text);
        assert_eq!(uploads(&stop), []);
    }
}

#[test]
fn a_name_change_shows_the_head_before_both_names_in_bold() {
    let names = "**OldSteve** is now **Steve**";
    let blank = format!("-# {BLANK}\u{2002}{names}");
    let with_head = format!("-# {}{names}", head(STEVE, 77));
    for (case, heads, upload, expected, edited) in [
        ("there", vec![(STEVE.as_str(), 77)], None, &with_head, None),
        ("arrives", vec![], Some(Some(77)), &blank, Some(&with_head)),
        ("fails", vec![], Some(None), &blank, None),
    ] {
        let renamed = seen_members(&[(STEVE, "OldSteve", 1_690_000_000)]);
        let (mut core, now) = heads_core(renamed, &heads);
        core.handle(line("Guild > Steve joined."), now);
        let mojang = fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
        let posts: Vec<Action> = (core.handle(mojang, now).into_iter())
            .filter(|post| {
                shown(std::slice::from_ref(post))
                    .concat()
                    .contains(" is now ")
            })
            .collect();
        assert_eq!(shown(&posts), [expected], "{case}");
        let Some(upload) = upload else {
            continue;
        };
        core.handle(posted(&posts, Some(message(601))), now);
        let actions = core.handle(uploaded(STEVE, upload), now);
        let edited: Vec<(u64, &str)> = (edited.into_iter())
            .map(|text| (601, text.as_str()))
            .collect();
        assert_eq!(edits(&actions), edited, "{case}");
        // After a failed upload, the next card has no blank mark either.
        if upload.is_none() {
            let back = fetched(
                Fetch::NameOfUuid(STEVE),
                &format!(r#"{{"id":"{STEVE}","name":"OldSteve"}}"#),
            );
            assert_eq!(
                shown(&core.handle(back, now)),
                ["-# **Steve** is now **OldSteve**"]
            );
        }
    }
}

#[test]
fn two_mutes_go_out_in_their_order() {
    let second = "[MVP+] Alex has muted Bob for 1h";
    let (mut core, now) = heads_core(
        seen_members(&[(ALEX, "Alex", 1_600_000_000), (BOB, "Bob", 1_600_000_000)]),
        &[
            (STEVE.as_str(), 77),
            (ALEX.as_str(), 78),
            (BOB.as_str(), 79),
        ],
    );
    assert!(shown(&core.handle(line(MUTE), now)).is_empty());
    assert!(shown(&core.handle(line(second), now)).is_empty());
    let found = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    let (alex, steve, bob) = (head(ALEX, 78), inline(STEVE, 77), inline(BOB, 79));
    assert_eq!(
        shown(&found),
        [
            format!("{alex}[MVP+] Alex muted {steve}**[VIP] Steve** for 1h"),
            format!("{alex}[MVP+] Alex muted {bob}**Bob** for 1h"),
        ]
    );
}

// Each text holds what the core writes for Alex's head.
#[test]
fn text_from_outside_makes_no_place() {
    let place = head_place(Some(ALEX));
    let emoji = head(ALEX, 78);
    let emoji = emoji.trim_end();
    let heads = [(STEVE.as_str(), 77), (ALEX.as_str(), 78)];

    let (mut core, now) = heads_core(members(), &heads);
    for text in [&place, &format!("\\{place}"), &format!("`{place}`")] {
        let actions = core.handle(line(&format!("Guild > Steve: {text} hi")), now);
        let shown = format!("{actions:?}");
        assert!(shown.contains("hi") && !shown.contains(emoji), "{shown}");
    }

    let mut mention = discord("Bob", "!skills <@8>");
    if let Event::DiscordMessage(message) = &mut mention {
        message.names.users.insert(8, place.clone());
    }
    let actions = core.handle(mention, now);
    let answer = format!("{:?}", shown_over_time(&mut core, actions, now));
    assert!(
        answer.contains("has no linked") && !answer.contains(emoji),
        "{answer}"
    );

    let (mut core, now) = settled_core();
    core.handle(listed(&heads), now);
    core.handle(slash_with_roles("log", 7, "t1", &[OFFICER_ROLE]), now);
    let dashes = "-".repeat(53);
    let answer = line(&format!("{dashes}\nGuild Log\n{place}hi\n{dashes}"));
    let log = format!("{:?}", core.handle(answer, now));
    assert!(
        log.contains("```\\nGuild Log") && !log.contains(emoji),
        "{log}"
    );

    for name in [place.clone(), format!("\\{place}")] {
        let (mut core, now) = ranked_core_with(ranked_kept());
        core.handle(listed(&heads), now);
        let mut mute = officer_slash("mute", &["Steve", "1h"], "t1");
        if let Event::SlashCommand(slash) = &mut mute {
            slash.author.display_name = name;
        }
        core.handle(mute, now);
        let actions = core.handle(line(MUTED), now);
        let text = shown(&actions)[0];
        assert!(text.contains(&inline(STEVE, 77)), "{text}");
        assert!(!text.contains(emoji), "{text}");
    }
}
