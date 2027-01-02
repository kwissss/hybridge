use super::board_heads::{BLANK, emoji, emojis_of, plain_places, stand_in_one_line, uploads};
use super::head_emojis::uploaded;
use super::player_links::{directory_knows, uuid_for};
use super::top_week::{board, deferred, shown, top};
use super::*;

const DASHES: &str = "-----------------------------------------------------";
const HEADER: &str = "Top Guild Experience                            01/01/2027 (today)";
const HEADING: &str = "### Top members · today";

// Hypixel's list in one packet, and the answer to it.
fn answered(known: &[&str], emojis: &[(PlayerUuid, u64)], lines: &[&str]) -> Vec<Action> {
    let (mut core, now) = asked(known, emojis);
    core.handle(framed(lines), now)
}

fn asked(known: &[&str], emojis: &[(PlayerUuid, u64)]) -> (Core, Instant) {
    let (mut core, now) = settled_core_with(Kept {
        player_names: directory_knows(known),
        ..Kept::default()
    });
    for event in emojis_of(emojis) {
        core.handle(event, now);
    }
    let actions = top(&mut core, "today", "t1", now);
    assert_eq!(
        actions,
        [deferred("t1"), Action::SendInGame("g top".into())]
    );
    (core, now)
}

fn framed(lines: &[&str]) -> Event {
    line(&format!("{DASHES}\n{}\n{DASHES}", lines.join("\n")))
}

fn code_block(lines: &[&str]) -> Card {
    let text = format!("```\n{}\n```", lines.join("\n"));
    answer("Top Members", &text, GREEN)
}

// The lines were captured from Hypixel, with made-up names.
#[test]
fn the_list_of_today_is_a_board_with_the_hypixel_ranks() {
    let lines = [
        HEADER,
        "1. [VIP] Alex  27,357 Guild Experience",
        "2. [MVP+] Bob  26,846 Guild Experience",
    ];
    // Hypixel can send its lines in one packet or one by one.
    let (mut core, now) = asked(&["Alex"], &[(ALEX, 1)]);
    let mut one_by_one = core.handle(line(DASHES), now);
    for text in lines.iter().chain([&DASHES]) {
        one_by_one.extend(core.handle(line(text), now));
    }
    for actions in [answered(&["Alex"], &[(ALEX, 1)], &lines), one_by_one] {
        let card = shown(&actions, "t1");
        // The bridge does not know Bob's UUID, and asks nobody for it.
        let rows = format!(
            "#1 {} **[VIP] Alex** · 27,357\n#2 {BLANK} **[MVP+] Bob** · 26,846",
            emoji(ALEX, 1)
        );
        assert_eq!(board(&card), [HEADING, &rows]);
        stand_in_one_line(&card.sections[1]);
        assert_eq!(without_saves(actions).len(), 1);
    }
}

#[test]
fn ten_members_of_today_stand_in_one_line() {
    let list = [
        "1. [MVP++] Steve  1,234,567 Guild Experience",
        "2. Under_Score_  26,846 Guild Experience",
        "3. [VIP+] Alex  9,000 Guild Experience",
        "4. Bob  8,000 Guild Experience",
        "5. Carl  7,000 Guild Experience",
        "6. Dave  6,000 Guild Experience",
        "7. 123456  5,000 Guild Experience",
        "8. [YOUTUBE] Eve  400 Guild Experience",
        "9. Frank  30 Guild Experience",
        "10. Grace  2 Guild Experience",
    ];
    let mut lines = vec![HEADER];
    lines.extend(list);
    let known = ["Steve", "Under_Score_", "Alex"];
    let (mut core, now) = asked(&known, &[(STEVE, 1)]);
    let actions = core.handle(framed(&lines), now);
    let card = shown(&actions, "t1");
    let rows = format!(
        "#1 {} **[MVP++] Steve** · 1,234,567\n\
         #2 {BLANK} **Under\\_Score\\_** · 26,846\n\
         #3 {BLANK} **[VIP+] Alex** · 9,000\n\
         #4 {BLANK} **Bob** · 8,000\n\
         #5 {BLANK} **Carl** · 7,000\n\
         #6 {BLANK} **Dave** · 6,000\n\
         #7 {BLANK} **123456** · 5,000\n\
         #8 {BLANK} **[YOUTUBE] Eve** · 400\n\
         #9 {BLANK} **Frank** · 30\n\
         #10 {BLANK} **Grace** · 2",
        emoji(STEVE, 1)
    );
    assert_eq!(board(&card), [HEADING, &rows]);
    stand_in_one_line(&card.sections[1]);
    // The missing heads of the players whom the bridge knows upload for the next answer.
    let score = uuid_for("Under_Score_");
    assert_eq!(uploads(&actions), [score, ALEX]);
    let filled = core.handle(uploaded(score, Some(2)), now);
    assert_eq!(without_saves(filled), []);
    let later = now + Duration::from_secs(60);
    top(&mut core, "", "t2", later);
    let again = shown(&core.handle(framed(&lines), later), "t2");
    let rows = plain_places(&again.sections[1]);
    let second = rows.lines().nth(1).unwrap();
    let expected = format!("#2 {} **Under\\_Score\\_** · 26,846", emoji(score, 2));
    assert_eq!(second, expected);
}

#[test]
fn an_unknown_or_missing_line_shows_the_list_of_today_as_it_came() {
    let alex = "1. [VIP] Alex  27,357 Guild Experience";
    let bob = "2. [MVP+] Bob  26,846 Guild Experience";
    let cases: [(&str, &[&str]); 11] = [
        ("no row", &[HEADER, "Nothing here"]),
        ("another header", &["Best Guild Experience", alex, bob]),
        (
            "another day",
            &["Top Guild Experience   12/31/2026", alex, bob],
        ),
        ("no header", &[alex, bob]),
        ("the first row is missing", &[HEADER, bob]),
        (
            "a row in the middle is missing",
            &[HEADER, alex, "3. Carl  5 Guild Experience"],
        ),
        ("a new last line", &[HEADER, alex, bob, "Total: 54,203"]),
        ("a new line between", &[HEADER, alex, "Updated now", bob]),
        (
            "another unit",
            &[HEADER, alex, "2. [MVP+] Bob  26,846 Guild XP"],
        ),
        (
            "no number",
            &[HEADER, alex, "2. [MVP+] Bob  many Guild Experience"],
        ),
        (
            "no player name",
            &[HEADER, alex, "2. [MVP+] B*b  26,846 Guild Experience"],
        ),
    ];
    let known = answered(&["Alex", "Bob"], &[], &[HEADER, alex, bob]);
    assert_eq!(board(&shown(&known, "t1"))[0], HEADING);
    for (label, lines) in cases {
        let actions = answered(&["Alex", "Bob"], &[], lines);
        assert_eq!(shown(&actions, "t1"), code_block(lines), "{label}");
    }
}

#[test]
fn a_list_of_today_that_never_ends_shows_as_it_came() {
    let (mut core, now) = asked(&["Alex"], &[]);
    let lines = [HEADER, "1. [VIP] Alex  27,357 Guild Experience"];
    core.handle(line(DASHES), now);
    for text in lines {
        core.handle(line(text), now);
    }
    let actions = core.handle(Event::Tick, now + Duration::from_secs(10));
    assert_eq!(shown(&actions, "t1"), code_block(&lines));
}

// A refusal of one line is no list.
#[test]
fn a_refusal_of_the_list_of_today_stays_as_it_is() {
    let (mut core, now) = asked(&[], &[]);
    let refusal = "You must be in a guild to use this command!";
    let actions = core.handle(line(refusal), now);
    assert_eq!(shown(&actions, "t1"), answer("Top Members", refusal, GREEN));
}
