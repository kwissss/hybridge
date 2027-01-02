// The answers of /guildinfo, /quest, and /member, which show facts in place of Hypixel's text.
use super::members_page::fetches;
use super::player_links::{directory_knows, uuid_for};
use super::*;

const BOUNDARY: &str = "-----------------------------------------------------";

// Captured on 2026-12-19 in another guild, with a made-up guild and player.
const INFO: [&str; 15] = [
    "                       Lunar Foxes",
    "Created: 2025-03-27 18:14 GMT",
    "Members: 56/125",
    "Description: not set",
    "MOTD last edited by Steve at 2026-06-10 07:01 GMT",
    "Guild Exp: 141,399,916",
    "Guild Level: 54 (47% to Level 55)",
    "    Today:           208648 Guild Experience",
    "    Dec 18 2026:   214556 Guild Experience",
    "    Dec 17 2026:   213308 Guild Experience",
    "    Dec 16 2026:   206865 Guild Experience",
    "    Dec 15 2026:   209171 Guild Experience",
    "    Dec 14 2026:   211291 Guild Experience",
    "    Dec 13 2026:   234175 Guild Experience",
    BOUNDARY,
];

// Captured on 2027-01-01.
const QUEST: [&str; 9] = [
    "Guild Quest Progress",
    "To complete the quest, Guild Members need to complete Challenges in any game.",
    "Tier 1: 9/25",
    "Tier 2: 9/100",
    "Tier 3: 9/500",
    "Tier 4: 9/1,500",
    "Reward: 50,000 Guild Experience for each tier",
    "Resets in: 1 days, 0 hours, 54 minutes",
    BOUNDARY,
];

// Captured on 2027-01-01, with made-up names.
const MEMBER: [&str; 9] = [
    "Moonlit Harbor",
    "[MVP+] Steve",
    "Rank: Member",
    "Joined: 2025-12-02 08:23 GMT",
    "Guild Exp Contributions:",
    "    Today:           0 Guild Experience",
    "    Dec 31 2026:   3149 Guild Experience",
    "    Dec 30 2026:   17414 Guild Experience",
    BOUNDARY,
];

// 2025-12-02 08:23 UTC is 1764663780, by `date -u -d '2025-12-02 08:23' +%s`.
const STEVE_FACTS: &str = "**[MVP+] Steve**\n**Guild rank** · Member\n**Joined** · <t:1764663780:D>, <t:1764663780:R>\n**Guild experience** · 20,563 in 7 days";
const STEVE_DAYS: &str =
    "**Guild experience by day**\nToday · 0\nDec 31 · **3,149**\nDec 30 · **17,414**";

const QUEST_TIERS: &str =
    "**Tier 1** · 9 of 25\n**Tier 2** · 9 of 100\n**Tier 3** · 9 of 500\n**Tier 4** · 9 of 1,500";

// The card after the command and the lines of its answer. Nothing else leaves the core.
fn answered(core: &mut Core, now: Instant, command: &str, lines: &[&str]) -> Card {
    let mut event = slash(command, 7, "t1");
    if let Event::SlashCommand(slash) = &mut event
        && command == "member"
    {
        slash.arguments = vec!["steve".into()];
    }
    let mut actions = core.handle(event, now);
    assert_eq!(fetches(&actions), Vec::<&Fetch>::new());
    actions.clear();
    for text in [&[BOUNDARY], lines].concat() {
        actions.extend(core.handle(line(text), now));
    }
    match actions.as_slice() {
        [Action::EditResponse { card, .. }] => card.clone(),
        _ => panic!("{command}: {actions:?}"),
    }
}

// The bridge knows no UUID of a player who is not online.
fn card_of(command: &str, lines: &[&str]) -> Card {
    let (mut core, now) = settled_core();
    answered(&mut core, now, command, lines)
}

fn facts(sections: &[&str]) -> Card {
    let sections = sections.iter().map(ToString::to_string).collect();
    Card::new(GREEN, None, sections, Vec::new())
}

fn in_code_block(title: &str, lines: &[&str]) -> Card {
    let shown: Vec<&str> = (lines.iter())
        .filter(|line| **line != BOUNDARY)
        .map(|line| line.trim())
        .collect();
    answer(title, &format!("```\n{}\n```", shown.join("\n")), GREEN)
}

// The lines with one of them written in another way.
fn with<'a>(lines: &[&'a str], from: &str, to: &'a str) -> Vec<&'a str> {
    assert!(lines.contains(&from), "{from}");
    (lines.iter())
        .map(|line| if *line == from { to } else { line })
        .collect()
}

#[test]
fn guild_info_shows_facts_and_the_experience_of_each_day() {
    let days = "**Guild experience by day**\nToday · **208,648**\nDec 18 · **214,556**\nDec 17 · **213,308**\nDec 16 · **206,865**\nDec 15 · **209,171**\nDec 14 · **211,291**\nDec 13 · **234,175**";
    // 2025-03-27 18:14 UTC is 1743099240, by `date -u -d '2025-03-27 18:14' +%s`.
    let values = "**Level** · 54 (47% to Level 55)\n**Members** · 56/125\n**Created** · <t:1743099240:D>\n**Guild experience** · 141,399,916";
    let described = |text| with(&INFO, INFO[3], text);
    let rows = [
        ("captured: no description", INFO.into(), "**Lunar Foxes**"),
        (
            "a description",
            described("Description: We *fish*: join us"),
            "**Lunar Foxes**\nWe \\*fish\\*: join us",
        ),
        (
            "a description that looks like a heading",
            described("Description: # Big"),
            "**Lunar Foxes**\n\\# Big",
        ),
        (
            "a name with an underscore",
            with(&INFO, INFO[0], "Lunar_Foxes_"),
            "**Lunar\\_Foxes\\_**",
        ),
    ];
    for (label, lines, name) in rows {
        assert_eq!(
            card_of("guildinfo", &lines),
            facts(&[name, values, days]),
            "{label}"
        );
    }
}

#[test]
fn quest_shows_each_tier_and_when_it_resets() {
    let heading = "### Guild quest\nGuild members complete challenges in any game.";
    // The bridge is at 1700000003 when the answer comes.
    let small = "-# Each tier gives 50,000 guild experience · Resets <t:1700089643:R>".to_string();
    assert_eq!(
        card_of("quest", &QUEST),
        facts(&[heading, QUEST_TIERS, &small]),
        "captured"
    );
    let finished = with(&QUEST, "Tier 1: 9/25", "Tier 1: 25/25");
    assert_eq!(
        card_of("quest", &finished),
        facts(&[heading, &QUEST_TIERS.replace("9 of 25", "25 of 25"), &small]),
    );
}

#[test]
fn member_shows_facts_the_head_and_the_experience_of_each_day() {
    assert_eq!(
        card_of("member", &MEMBER),
        facts(&[STEVE_FACTS, STEVE_DAYS]),
        "captured, and the bridge doesn't know the UUID"
    );
    let (mut core, now) = settled_core_with(Kept {
        player_names: directory_knows(&["Steve"]),
        ..Kept::default()
    });
    let large_head = Card::in_depth(
        GREEN,
        Some(uuid_for("Steve")),
        vec![STEVE_FACTS.into(), STEVE_DAYS.into()],
        Vec::new(),
    );
    assert_eq!(answered(&mut core, now, "member", &MEMBER), large_head);
    for (written, shown) in [("Steve", "Steve"), ("[VIP] Steve_", "[VIP] Steve\\_")] {
        assert_eq!(
            card_of("member", &with(&MEMBER, "[MVP+] Steve", written)),
            facts(&[&STEVE_FACTS.replace("[MVP+] Steve", shown), STEVE_DAYS]),
            "{written}"
        );
    }
}

// Hypixel's text shows whole, and never a part of the facts.
#[test]
fn a_missing_or_an_unknown_line_shows_the_whole_text_in_a_code_block() {
    let commands = [
        ("guildinfo", "Guild Info", &INFO[..]),
        ("quest", "Guild Quest", &QUEST[..]),
        ("member", "Guild Member", &MEMBER[..]),
    ];
    for (command, title, captured) in commands {
        let end = captured.len() - 1;
        for at in 0..=end {
            let mut more = captured.to_vec();
            more.insert(at, "Something: new");
            assert_eq!(
                card_of(command, &more),
                in_code_block(title, &more),
                "{command}: a new line at {at}"
            );
            // The card needs no line about the MOTD, and a young guild has fewer days. The next
            // test has a list of days with a gap.
            let days =
                captured[at].ends_with(" Guild Experience") && !captured[at].contains("Today");
            if at == end || days || captured[at].starts_with("MOTD") {
                continue;
            }
            let mut fewer = captured.to_vec();
            fewer.remove(at);
            assert_eq!(
                card_of(command, &fewer),
                in_code_block(title, &fewer),
                "{command}: without {:?}",
                captured[at]
            );
        }
    }
}

#[test]
fn a_line_in_an_unknown_form_shows_the_whole_text_in_a_code_block() {
    let info = |from, to| ("guildinfo", "Guild Info", with(&INFO, from, to));
    let quest = |from, to| ("quest", "Guild Quest", with(&QUEST, from, to));
    let member = |from, to| ("member", "Guild Member", with(&MEMBER, from, to));
    let rows = [
        info(INFO[1], "Created: 2025-02-30 18:14 GMT"),
        info(INFO[1], "Created: 2025-03-27 18:14 EST"),
        info(INFO[2], "Members: 56"),
        info(INFO[5], "Guild Exp: 141.3M"),
        info(INFO[6], "Guild Level: 54"),
        info(INFO[6], "Guild Level: 54 (almost)"),
        info(INFO[7], "Today: many Guild Experience"),
        info(INFO[9], "Dec 16 2026: 213308 Guild Experience"),
        info(INFO[9], "Dec 32 2026: 213308 Guild Experience"),
        info(INFO[9], "Yesterday: 213308 Guild Experience"),
        quest(
            QUEST[1],
            "To complete the quest, Guild Members need to complete Challenges in Bed Wars.",
        ),
        quest(QUEST[2], "Tier 1: COMPLETED"),
        quest(QUEST[3], "Tier 3: 9/100"),
        quest(QUEST[6], "Reward: a hat for each tier"),
        quest(QUEST[7], "Resets in: a while"),
        member(MEMBER[1], "[MVP+] Steve the Great"),
        member(MEMBER[3], "Joined: yesterday"),
        member(MEMBER[6], "Dec 29 2026: 3149 Guild Experience"),
        member(MEMBER[7], "Dec 30 2026: 17414 Experience"),
    ];
    for (command, title, lines) in rows {
        assert_eq!(
            card_of(command, &lines),
            in_code_block(title, &lines),
            "{lines:?}"
        );
    }
    let mut week: Vec<&str> = INFO[7..14].to_vec();
    week.push("Dec 12 2026: 5 Guild Experience");
    let eight_days = [&MEMBER[..5], &week].concat();
    let closed = [&eight_days[..], &[BOUNDARY]].concat();
    assert_eq!(
        card_of("member", &closed),
        in_code_block("Guild Member", &closed),
        "more days than the 7 of the sum"
    );
}

// The wait ends before the closing frame, so lines can be missing.
#[test]
fn an_answer_that_was_cut_short_shows_in_a_code_block() {
    let (mut core, now) = settled_core();
    core.handle(slash("guildinfo", 7, "t1"), now);
    let cut = &INFO[..10];
    for text in [&[BOUNDARY], cut].concat() {
        assert_eq!(core.handle(line(text), now), []);
    }
    let ended = core.handle(Event::Tick, now + Duration::from_secs(10));
    assert!(
        ended.contains(&Action::EditResponse {
            interaction: interaction("t1"),
            card: in_code_block("Guild Info", cut),
        }),
        "{ended:?}"
    );
}
