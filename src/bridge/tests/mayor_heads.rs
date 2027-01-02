// The heads of the mayors: their emojis, and the posts and answers that show them.
use super::head_emojis::{listed, uploaded};
use super::live_answers::{from_both, told};
use super::next_mayor::{asked_of, core_at, with_candidates};
use super::skyblock_events::{
    ELECTION, OPEN_ELECTION, before_voting, card_of, core_before, posted, voting,
};
use super::*;

// Emoji IDs that the test helpers keep as they are.
const HEADS: [(&str, u64); 12] = [
    ("mayor_aatrox", 8_000_001),
    ("mayor_cole", 8_000_002),
    ("mayor_diana", 8_000_003),
    ("mayor_diaz", 8_000_004),
    ("mayor_finnegan", 8_000_005),
    ("mayor_foxy", 8_000_006),
    ("mayor_marina", 8_000_007),
    ("mayor_paul", 8_000_008),
    ("mayor_dante", 8_000_009),
    ("mayor_derpy", 8_000_010),
    ("mayor_jerry", 8_000_011),
    ("mayor_scorpius", 8_000_012),
];

// No vote is open in the SkyBlock calendar at this time. Year 533 starts at 1797760500, the vote
// before it ends 105600 seconds later, and the next one opens 217200 seconds after the start.
const NO_VOTE: u64 = 1_797_900_000;
// In the vote of year 533, which ends at 1798312500.
const VOTE: u64 = 1_798_054_500;

fn marks() -> Vec<(&'static str, u64)> {
    Mark::ALL
        .iter()
        .map(|mark| mark.name())
        .zip(900..)
        .collect()
}

// The upload that runs, or None.
fn upload(actions: &[Action]) -> Option<Mayor> {
    let uploads: Vec<Mayor> = (actions.iter())
        .filter_map(|action| match action {
            Action::UploadMayorHead(mayor) => Some(*mayor),
            _ => None,
        })
        .collect();
    assert!(uploads.len() <= 1, "{actions:?}");
    uploads.first().copied()
}

fn answer(mayor: Mayor, id: Option<u64>) -> Event {
    Event::MayorHeadUploaded {
        mayor,
        emoji: id.map(|id| NonZeroU64::new(id).unwrap()),
    }
}

// The names of the uploads that follow the list, when each of them works.
fn uploads_after(core: &mut Core, emojis: &[(&str, u64)], now: Instant) -> Vec<String> {
    let mut names = Vec::new();
    let mut next = upload(&core.handle(listed(emojis), now));
    while let Some(mayor) = next {
        names.push(mayor.emoji_name());
        next = upload(&core.handle(answer(mayor, Some(9_000_000)), now));
    }
    names
}

#[test]
fn after_a_start_only_the_missing_heads_are_uploaded_one_at_a_time() {
    for (listed, expected) in [
        (&HEADS[..0], HEADS.to_vec()),
        (&HEADS[1..11], vec![HEADS[0], HEADS[11]]),
        (&HEADS[..], vec![]),
    ] {
        let mut core = core_from(settings());
        let emojis = [&marks(), listed].concat();
        let expected: Vec<&str> = expected.iter().map(|(name, _)| *name).collect();
        assert_eq!(uploads_after(&mut core, &emojis, Instant::now()), expected);
    }
}

// A second emoji of a name would follow.
#[test]
fn without_the_list_of_emojis_no_head_is_uploaded() {
    let mut core = core_from(settings());
    let actions = core.handle(Event::HeadEmojis(None), Instant::now());
    assert_eq!(upload(&actions), None);
}

// The texture IDs stand in issue #769.
#[test]
fn each_head_comes_from_the_texture_of_its_mayor() {
    let expected = [
        (
            "mayor_aatrox",
            "c1bdf505bb8c0f1f3365a03032de1931663ff71c57e022558de312b8f1b5c445",
        ),
        (
            "mayor_cole",
            "16422de08848952d1cbead66bbbad6f07191bdcc952f3d1036aeb0c22938f39b",
        ),
        (
            "mayor_diana",
            "83cc1cf672a4b2540be346ead79ac2d9ed19d95b6075bf95be0b6d0da61377be",
        ),
        (
            "mayor_diaz",
            "9cf4737cd444b590545734a6408cbe23c182f4283f167a3e3c09532ccbef17f9",
        ),
        (
            "mayor_finnegan",
            "e7747fbee9fb39be39b00d3d483eb2f88b4bae82417ab5cb1b1aa930dd7b6689",
        ),
        (
            "mayor_foxy",
            "3485a717fa0f51d7fadc66a5d5e9853905bef914e3b2848a2f128e63d2db87",
        ),
        (
            "mayor_marina",
            "807fc9bee8d3344e840e4031a37249a4c3c87fc80cf16432cc5c2153d1f9c53d",
        ),
        (
            "mayor_paul",
            "1b59c43d8dbccfd7ec6e6394b6304b70d4ed315add0494ee77c733f41818c73a",
        ),
        (
            "mayor_dante",
            "5af658e00ac0d0ce0686e79f59c067b9577c01ba57ad8c6575db8490c3161772",
        ),
        (
            "mayor_derpy",
            "f450d12692886c47b078a38f4d492acfe61216e2d0237ab82433409b3046b464",
        ),
        (
            "mayor_jerry",
            "822d8e751c8f2fd4c8942c44bdb2f5ca4d8ae8e575ed3eb34c18a86e93b",
        ),
        (
            "mayor_scorpius",
            "b386737afaf804f173e07750b77792ec1769a007a3b6170b7f7c382149bfc78c",
        ),
    ];
    let mut core = core_from(settings());
    let now = Instant::now();
    let mut textures = Vec::new();
    let mut next = upload(&core.handle(listed(&[]), now));
    while let Some(mayor) = next {
        textures.push((mayor.emoji_name(), mayor.texture));
        next = upload(&core.handle(answer(mayor, None), now));
    }
    assert_eq!(
        textures,
        expected.map(|(name, texture)| (name.to_string(), texture))
    );
}

fn others(count: usize) -> Vec<String> {
    (0..count).map(|n| format!("logo{n}")).collect()
}

// Steve joins while the app has these emojis beside its marks, and comes without a head yet.
fn notices_core() -> (Core, Instant) {
    ready_core_with((
        settings().with_login_notices(LoginNotices::On),
        seen_members(&[(STEVE, "Steve", 1_600_000_000)]),
    ))
}

// The marks, the others, and the head of Alex fill the app.
#[test]
fn a_full_app_gets_no_head_of_a_mayor_and_loses_no_head_of_a_player() {
    let others = others(1999 - Mark::ALL.len());
    let mut emojis = marks();
    emojis.extend(others.iter().map(String::as_str).zip(1000..));
    emojis.push((ALEX.as_str(), 77));
    let mut core = core_from(settings());
    let actions = core.handle(listed(&emojis), Instant::now());
    assert_eq!(upload(&actions), None, "{actions:?}");
    let deletes = |action: &Action| matches!(action, Action::DeleteEmoji { .. });
    assert!(!actions.iter().any(deletes), "{actions:?}");
    // One place is free, so the first mayor takes it, and the next one finds none.
    emojis.remove(Mark::ALL.len());
    let mut core = core_from(settings());
    assert_eq!(
        uploads_after(&mut core, &emojis, Instant::now()),
        ["mayor_aatrox"]
    );
}

// The app has the marks, the mayors, and the head of Alex, which goes for the one of Steve.
#[test]
fn a_players_head_never_takes_the_place_of_a_mayor() {
    let others = others(1999 - Mark::ALL.len() - HEADS.len());
    let mut emojis = [&marks()[..], &HEADS].concat();
    emojis.extend(others.iter().map(String::as_str).zip(1000..));
    emojis.push((ALEX.as_str(), 7_777_777));
    let without_aatrox = |(name, _): &(&str, u64)| *name != "mayor_aatrox";
    let uploading = emojis.iter().copied().filter(without_aatrox).collect();
    for (label, emojis) in [("listed", emojis), ("uploading", uploading)] {
        let (mut core, now) = notices_core();
        let running = upload(&core.handle(listed(&emojis), now));
        assert_eq!(running.is_some(), label == "uploading", "{label}");
        let actions = core.handle(line("Guild > Steve joined."), now);
        let replaced: Vec<u64> = (actions.iter())
            .filter_map(|action| match action {
                Action::UploadHeadEmoji { replaces, .. } => replaces.map(NonZeroU64::get),
                _ => None,
            })
            .collect();
        assert_eq!(replaced, [7_777_777], "{label}: {actions:?}");
    }
}

// The head of Steve takes the last place, which the failed upload gave back.
#[test]
fn a_failed_upload_gives_its_place_back_and_the_next_mayor_follows() {
    let others = others(1988 - Mark::ALL.len());
    let mut emojis = [&marks()[..], &HEADS[2..]].concat();
    emojis.extend(others.iter().map(String::as_str).zip(1000..));
    let (mut core, now) = notices_core();
    let first = upload(&core.handle(listed(&emojis), now)).unwrap();
    let second = upload(&core.handle(answer(first, None), now)).unwrap();
    assert_eq!(
        [first, second].map(Mayor::emoji_name),
        ["mayor_aatrox", "mayor_cole"]
    );
    assert_eq!(
        upload(&core.handle(answer(second, Some(9_000_000)), now)),
        None
    );
    let actions = core.handle(line("Guild > Steve joined."), now);
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::UploadHeadEmoji { replaces: None, .. })),
        "{actions:?}"
    );
    let done = core.handle(uploaded(STEVE, Some(5001)), now);
    assert_eq!(
        upload(&done),
        None,
        "a failed upload waits for the next start"
    );
}

const EN: &str = "\u{2002}";

#[test]
fn the_post_about_a_new_mayor_has_the_head_of_each_before_the_name() {
    let paul = |head: &str| {
        format!(
            "### {head}Paul is the new mayor\n**Marauder** · Dungeon reward chests are 20% cheaper.\n**EZPZ** · Gain 10 bonus score on dungeon runs.\n**Benediction** · Blessings are 25% stronger."
        )
    };
    let diana = |head: &str| {
        format!(
            "### {head}Diana is the minister\n**Mythological Ritual** · Minister Diana will sell the Griffin Pet, which lets you find Mythological Creatures and tons of unique items."
        )
    };
    let (paul_head, diana_head) = (
        format!("<:mayor_paul:8000008>{EN}"),
        format!("<:mayor_diana:8000003>{EN}"),
    );
    let mut alone: serde_json::Value = serde_json::from_str(ELECTION).unwrap();
    alone["mayor"].as_object_mut().unwrap().remove("minister");
    let alone = alone.to_string();
    let capitals = ELECTION.replace("\"Paul\"", "\"PAUL\"");
    let unknown = ELECTION.replace("\"Paul\"", "\"Aura\"");
    for (label, heads, election, expected) in [
        (
            "both",
            &HEADS[..],
            ELECTION,
            vec![paul(&paul_head), diana(&diana_head)],
        ),
        (
            "one head",
            &HEADS[..3],
            ELECTION,
            vec![paul(""), diana(&diana_head)],
        ),
        ("no head", &[], ELECTION, vec![paul(""), diana("")]),
        ("no minister", &HEADS, &alone, vec![paul(&paul_head)]),
        (
            "another case",
            &HEADS,
            &capitals,
            vec![paul(&paul_head).replace("Paul", "PAUL"), diana(&diana_head)],
        ),
        (
            "an unknown mayor",
            &HEADS,
            &unknown,
            vec![paul("").replace("Paul", "Aura"), diana(&diana_head)],
        ),
    ] {
        let (mut core, now) = core_before(settings().with_new_mayor(true), VOTE);
        core.handle(listed(heads), now);
        let before = election.replace(r#""year": 532"#, r#""year": 531"#);
        let before = before.replace(r#""year":532"#, r#""year":531"#);
        assert_ne!(before, election);
        posted(&mut core, &before, now);
        let news = posted(&mut core, election, now);
        let sections: Vec<&str> = expected.iter().map(String::as_str).collect();
        assert_eq!(news.first(), Some(&card_of(&sections)), "{label}");
    }
}

#[test]
fn the_post_about_the_voting_has_a_head_for_each_candidate_and_the_end_when_it_is_known() {
    let candidate = |heads: bool, head: &str, name: &str, perks: &str| {
        let head = if heads {
            format!("<:{head}>{EN}")
        } else {
            String::new()
        };
        format!("{head}**{name}** · {perks}")
    };
    let ends = "-# Voting ends <t:1798312500:f>, <t:1798312500:R>";
    for (heads, time, end) in [
        (true, VOTE, Some(ends)),
        (false, VOTE, Some(ends)),
        (true, NO_VOTE, None),
    ] {
        let (mut core, now) = core_before(settings().with_election_opens(true), time);
        core.handle(listed(if heads { &HEADS } else { &[] }), now);
        posted(&mut core, &before_voting(), now);
        let news = posted(&mut core, OPEN_ELECTION, now);
        let candidates = [
            ("mayor_diana:8000003", "Diana", "Sharing is Caring"),
            (
                "mayor_aatrox:8000001",
                "Aatrox",
                "Slayer XP Buff, Pathfinder",
            ),
            ("mayor_marina:8000007", "Marina", "Luck of the Sea 2.0"),
            (
                "mayor_cole:8000002",
                "Cole",
                "Prospection, Mining XP Buff, Mining Fiesta, Molten Forge",
            ),
            (
                "mayor_diaz:8000004",
                "Diaz",
                "Stock Exchange, Volume Trading",
            ),
        ]
        .map(|(head, name, perks)| candidate(heads, head, name, perks));
        let mut sections = vec!["### The mayor election has started"];
        sections.extend(candidates.iter().map(String::as_str));
        sections.extend(end);
        let line = "Voting for the next mayor is open. The candidates are Diana, Aatrox, Marina, Cole, and Diaz.";
        assert_eq!(news, [voting(&sections), gc(line)], "{heads} {time}");
    }
}

// Hypixel's chat changes "EZPZ", and the bridge channel shows a changed line without the heads.
#[test]
fn mayor_has_the_head_of_each_right_before_the_name() {
    let election = ELECTION.replace("EZPZ", "Prospection");
    for (heads, post) in [
        (
            &HEADS[..],
            "Mayor <:mayor_paul:8000008> **Paul** with Marauder, Prospection, and Benediction\n\
             Minister <:mayor_diana:8000003> **Diana** with Mythological Ritual",
        ),
        (
            &[],
            "Mayor **Paul** with Marauder, Prospection, and Benediction\n\
             Minister **Diana** with Mythological Ritual",
        ),
    ] {
        for asks in from_both("!mayor") {
            let (mut core, now) = settled_core_with(knows_steve());
            core.handle(listed(heads), now);
            let mut actions = core.handle(asks, now);
            actions.extend(core.handle(fetched(Fetch::Election, &election), now));
            assert_eq!(
                told(shown_over_time(&mut core, actions, now)),
                (
                    "gc Mayor Paul with Marauder, Prospection, and Benediction, minister Diana with Mythological Ritual.".into(),
                    post.into()
                )
            );
        }
    }
}

// What the bridge channel shows, and the line in the game, which is the same with and without heads.
fn next_mayor(election: &str, time: u64) -> String {
    let [with, without] = [&HEADS[..], &[]].map(|heads| {
        let (mut core, now) = core_at(settings(), time);
        core.handle(listed(heads), now);
        let [asks, _] = from_both("!nextmayor");
        asked_of(&mut core, now, election, asks)
    });
    assert_eq!(with.0, without.0);
    assert!(!with.0.contains('<'), "{}", with.0);
    assert!(!without.1.contains("<:"), "{}", without.1);
    with.1
}

// Derpy runs next in the vote of year 536, which opens at 1799316900.
#[test]
fn nextmayor_has_the_heads_of_the_first_two_or_of_the_next_special_mayor() {
    let derpy = "Derpy is up for election <t:1799316900:R>.";
    let derpy_head = format!("<:mayor_derpy:8000010>{EN}{derpy}");
    assert_eq!(
        next_mayor(OPEN_ELECTION, VOTE),
        format!(
            "<:mayor_cole:8000002>{EN}**Cole** leads with 67% and brings Prospection, Mining XP Buff, Mining Fiesta, and Molten Forge\n\
             <:mayor_diaz:8000004>{EN}Diaz 16%, would be minister with Stock Exchange\n\
             Aatrox 13%, Diana 2%, Marina 2%\n\
             Voting ends <t:1798312500:R>\n{derpy}"
        )
    );
    let candidates = ["Aatrox", "Paul"].map(|name| serde_json::json!({"name": name, "perks": []}));
    assert_eq!(
        next_mayor(&with_candidates(candidates.to_vec().into()), VOTE),
        format!("The candidates are Aatrox and Paul, voting ends <t:1798312500:R>.\n{derpy}")
    );
    assert_eq!(
        next_mayor(ELECTION, NO_VOTE),
        format!("Voting for the next mayor opens <t:1797977700:R>.\n{derpy_head}")
    );
    assert_eq!(
        next_mayor(ELECTION, VOTE),
        format!("Voting for the next mayor opens soon.\n{derpy_head}")
    );
}
