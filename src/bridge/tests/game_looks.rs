// The answers of the games and the chips on Discord, and their lines in the game.
use super::board_heads::{BLANK, emoji, emojis_of, plain_places, stands_in_one_line, widths};
use super::chips::{account, chips_core, on};
use super::dice_rolls::{count, dice_core, dice_kept, side};
use super::fun::{numbers, steve_types};
use super::head_emojis::{head, listed};
use super::interaction_answers::slash_with;
use super::live_answers::told;
use super::next_ranks::answer_card;
use super::player_links::{directory_knows, link, uuid_for};
use super::*;

fn card(text: &str, color: u32) -> Card {
    Card::new(color, None, vec![text.into()], Vec::new())
}

// Alice asks with a slash command, as member 7, whose player is Steve when they are linked.
fn asked(
    linked: bool,
    heads: &[(&str, u64)],
    script: &[(u32, u32)],
    (name, arguments): (&str, &[&str]),
) -> Vec<Action> {
    let links = if linked {
        vec![link(7, "Steve")]
    } else {
        vec![]
    };
    let kept = Kept {
        player_names: directory_knows(&["Steve", "Bob"]),
        links,
        ..Kept::default()
    };
    let (mut core, now) = settled_core_with((on(), kept, numbers(script)));
    core.handle(listed(heads), now);
    core.handle(slash_with(OTHER_CHANNEL, name, arguments), now)
}

fn uploads(actions: &[Action]) -> Vec<PlayerUuid> {
    let uploads = actions.iter().filter_map(|action| match action {
        Action::UploadHeadEmoji { uuid, .. } => Some(*uuid),
        _ => None,
    });
    uploads.collect()
}

type Row = (
    (&'static str, &'static [&'static str]),
    Vec<(u32, u32)>,
    u32,
    &'static str,
);

fn with_head_ready_or_missing(rows: Vec<Row>) {
    for (command, script, color, text) in rows {
        let steve = head(STEVE, 77);
        let actions = asked(true, &[(STEVE.as_str(), 77)], &script, command);
        assert_eq!(uploads(&actions), [], "{command:?}");
        let expected = card(&format!("{steve}{text}"), color);
        assert_eq!(answer_card(actions), expected, "{command:?}");

        let actions = asked(true, &[], &script, command);
        assert_eq!(uploads(&actions), [STEVE], "{command:?}");
        assert_eq!(answer_card(actions), card(text, color), "{command:?}");
    }
}

#[test]
fn an_answer_has_the_head_and_no_title_and_its_results_in_bold() {
    with_head_ready_or_missing(vec![
        (
            ("dice", &[""]),
            side(Dice::Normal, 1),
            GREEN,
            "**Alice** rolled a **1** on the Archfiend Dice, **-120** health.",
        ),
        (
            ("coinflip", &[]),
            vec![(2, 0)],
            GREEN,
            "**Alice** flipped **heads**.",
        ),
        (
            ("8ball", &["Will it drop?"]),
            vec![(12, 0)],
            GREEN,
            "**Alice**, RNGesus says yes.",
        ),
        (
            ("pick", &["Dungeons, Slayer"]),
            vec![(2, 1)],
            GREEN,
            "**Alice**, I pick **Slayer**.",
        ),
        (
            ("balance", &[""]),
            vec![],
            GREEN,
            "**Steve** has **500** chips.",
        ),
        (
            ("dicestats", &[""]),
            vec![],
            GREEN,
            "**Steve** has no dice rolls yet.",
        ),
        (
            ("bet", &["flip", "100"]),
            vec![(2, 0)],
            GREEN,
            "**Alice** flipped **heads** and won **100** chips.\n-# Alice now has 600 chips.",
        ),
        (
            ("bet", &["flip", "499"]),
            vec![(2, 1)],
            RED,
            "**Alice** flipped **tails** and lost **499** chips.\n-# Alice now has 1 chip.",
        ),
        (
            ("slots", &["100"]),
            vec![(6, 2), (6, 0), (6, 2)],
            YELLOW,
            "**Alice** spun **Gold**, **Coal**, **Gold** and got the bet back.\n\
             -# Alice now has 500 chips.",
        ),
        (
            ("daily", &[]),
            vec![],
            GREEN,
            "**Alice** got **250** chips.\n-# Alice now has 750 chips.",
        ),
        (
            ("pay", &["Bob", "200"]),
            vec![],
            GREEN,
            "**Steve** paid **200** chips to **Bob**.\n-# Steve now has 300 chips.",
        ),
    ]);
}

#[test]
fn a_refusal_has_only_the_name_in_bold() {
    with_head_ready_or_missing(vec![
        (
            ("dice", &["low"]),
            vec![],
            RED,
            "**Alice**, roll with /dice or /dice high, or see /dicestats and /dicetop.",
        ),
        (
            ("bet", &["flip", "501"]),
            vec![],
            RED,
            "**Alice**, you only have 500 chips. Get more with /daily.",
        ),
        (
            ("pick", &["Dungeons"]),
            vec![],
            RED,
            "**Alice**, give me at least two things to pick from, like /pick Dungeons, Slayer.",
        ),
    ]);
}

#[test]
fn a_member_without_a_link_has_no_head() {
    let no_link =
        "**Alice**, link your Minecraft account with /link first. Then you can use chips.";
    let rows: [Row; 9] = [
        (
            ("dice", &[""]),
            side(Dice::Normal, 6),
            GREEN,
            "**Alice** rolled a **6** on the Archfiend Dice and won **15M** coins!",
        ),
        (
            ("coinflip", &[]),
            vec![(2, 1)],
            GREEN,
            "**Alice** flipped **tails**.",
        ),
        (
            ("8ball", &["Will it drop?"]),
            vec![(12, 1)],
            GREEN,
            "**Alice**, yep, easy.",
        ),
        (
            ("pick", &["Dungeons, Slayer"]),
            vec![(2, 0)],
            GREEN,
            "**Alice**, I pick **Dungeons**.",
        ),
        (("balance", &[""]), vec![], RED, no_link),
        (("bet", &["flip", "5"]), vec![], RED, no_link),
        (("slots", &["5"]), vec![], RED, no_link),
        (("daily", &[]), vec![], RED, no_link),
        (("pay", &["Bob", "5"]), vec![], RED, no_link),
    ];
    for (command, script, color, text) in rows {
        let actions = asked(false, &[(STEVE.as_str(), 77)], &script, command);
        assert_eq!(uploads(&actions), [], "{command:?}");
        assert_eq!(answer_card(actions), card(text, color), "{command:?}");
    }
}

// Discord would take the signs after a link for a part of it.
#[test]
fn a_link_in_a_picked_option_is_not_bold() {
    for (option, shown) in [
        (
            "Fishing https://example.com/a",
            "**Fishing** https://example.com/a",
        ),
        ("https://example.com/a", "https://example.com/a"),
        (
            "[Fish](https://example.com/a)",
            "\\[Fish](https://example.com/a)",
        ),
        (
            "Boss: Necron | _Storm_",
            "**Boss: Necron \\| \\_Storm\\_**.",
        ),
    ] {
        let options = format!("{option}, Slayer");
        let actions = asked(false, &[], &[(2, 0)], ("pick", &[&options]));
        let text = format!("**Alice**, I pick {shown}");
        assert_eq!(answer_card(actions), card(&text, GREEN), "{option}");
    }
}

#[test]
fn a_chips_answer_has_the_balance_in_small_text_on_discord_and_in_the_sentence_in_the_game() {
    let spin = |reels: [u32; 3]| reels.map(|reel| (6, reel)).to_vec();
    for (script, command, line, post) in [
        (
            vec![(2, 0)],
            "!bet flip 100",
            "Steve flipped heads and won 100 chips, and now has 600.",
            "**Steve** flipped **heads** and won **100** chips.\n-# Steve now has 600 chips.",
        ),
        (
            vec![(2, 1)],
            "!bet flip 1",
            "Steve flipped tails and lost 1 chip, and now has 499.",
            "**Steve** flipped **tails** and lost **1** chip.\n-# Steve now has 499 chips.",
        ),
        (
            side(Dice::High, 7),
            "!bet high 100",
            "Steve hit the jackpot with a 7 on the High Class Archfiend Dice and won 4,900 chips, \
             and now has 5,400.",
            "**Steve** hit the jackpot with a **7** on the High Class Archfiend Dice and won \
             **4,900** chips.\n-# Steve now has 5,400 chips.",
        ),
        (
            spin([5, 5, 5]),
            "!slots 100",
            "Steve spun Diamond, Diamond, Diamond and won 3,900 chips, and now has 4,400.",
            "**Steve** spun **Diamond**, **Diamond**, **Diamond** and won **3,900** chips.\n\
             -# Steve now has 4,400 chips.",
        ),
        (
            spin([2, 0, 2]),
            "!slots 100",
            "Steve spun Gold, Coal, Gold and got the bet back, and now has 500.",
            "**Steve** spun **Gold**, **Coal**, **Gold** and got the bet back.\n\
             -# Steve now has 500 chips.",
        ),
        (
            vec![],
            "!daily",
            "Steve got 250 chips, and now has 750.",
            "**Steve** got **250** chips.\n-# Steve now has 750 chips.",
        ),
        (
            vec![],
            "!pay Bob 200",
            "Steve paid 200 chips to Bob, and now has 300.",
            "**Steve** paid **200** chips to **Bob**.\n-# Steve now has 300 chips.",
        ),
    ] {
        let (mut core, now) = chips_core(on(), &["Steve", "Bob"], vec![], &script);
        let actions = core.handle(steve_types(command), now);
        let told = told(shown_over_time(&mut core, actions, now));
        assert_eq!(told, (format!("gc {line}"), post.into()), "{command}");
    }
}

#[test]
fn the_small_line_shows_a_name_as_typed() {
    let kept = Kept {
        player_names: directory_knows(&["_Eve_"]),
        links: vec![link(9, "_Eve_")],
        ..Kept::default()
    };
    let (mut core, now) = settled_core_with((on(), kept));
    let actions = core.handle(discord("_Al*ice_", "!daily"), now);
    let (line, post) = told(shown_over_time(&mut core, actions, now));
    assert_eq!(line, "gc _Al*ice_ got 250 chips, and now has 750.");
    assert_eq!(
        post,
        "**\\_Al\\*ice\\_** got **250** chips.\n-# \\_Al\\*ice\\_ now has 750 chips."
    );
}

// The players whose heads the board uploads, and its sections.
fn board(core: &mut Core, command: &str, now: Instant) -> (Vec<PlayerUuid>, Vec<String>) {
    let actions = core.handle(slash_with(OTHER_CHANNEL, command, &[]), now);
    let uploads = uploads(&actions);
    let card = answer_card(actions);
    assert_eq!((card.color, card.head), (Some(GREEN), None));
    (uploads, card.sections)
}

fn plain_sections(sections: &[String]) -> Vec<String> {
    sections.iter().map(|one| plain_places(one)).collect()
}

#[test]
fn dicetop_is_a_board_with_heads() {
    let rows = vec![
        count("Steve", Dice::Normal, 30, 3),
        count("Bob", Dice::Normal, 10, 0),
    ];
    let members = ["Steve", "Bob"];
    let (mut core, now) = dice_core(&members, dice_kept(&members, rows), &[]);
    for event in emojis_of(&[(STEVE, 77)]) {
        core.handle(event, now);
    }
    let (uploads, sections) = board(&mut core, "dicetop", now);
    assert_eq!(
        plain_sections(&sections),
        [
            "### Dice top",
            &format!(
                "#1 {} **Steve** · up 25M coins\n#2 {BLANK} **Bob** · down 6.7M coins",
                emoji(STEVE, 77)
            ),
            "**Biggest donor to the Archfiend** · Bob\n\
             **Everyone together** · up 18.3M coins",
            "-# 40 rolls, 3 sixes, no dyes",
        ]
    );
    assert_eq!(uploads, [BOB]);
}

// The digits have different widths, so the places would push the heads apart.
#[test]
fn baltop_is_a_board_with_its_heads_in_one_line() {
    let names: Vec<String> = (1..=12)
        .map(|number| format!("Player{number:02}"))
        .collect();
    let members: Vec<&str> = names.iter().map(String::as_str).collect();
    let rows = (members.iter().zip(1..))
        .map(|(name, place)| account(name, 40_000 - place * 1_000))
        .collect();
    let (mut core, now) = chips_core(on(), &members, rows, &[]);
    let first = uuid_for("Player01");
    for event in emojis_of(&[(first, 77)]) {
        core.handle(event, now);
    }
    let (uploads, sections) = board(&mut core, "baltop", now);
    stands_in_one_line(&widths(&sections[1]));
    let sections = plain_sections(&sections);
    assert_eq!(sections.len(), 3);
    assert_eq!(sections[0], "### Most chips");
    let shown: Vec<&str> = sections[1].lines().collect();
    assert_eq!(shown.len(), 10);
    assert_eq!(
        shown[0],
        format!("#1 {} **Player01** · 39,000 chips", emoji(first, 77))
    );
    assert_eq!(shown[9], format!("#10 {BLANK} **Player10** · 30,000 chips"));
    assert_eq!(
        sections[2],
        "-# Only players who have earned or used chips are on the board."
    );
    assert_eq!(uploads.len(), 9);
}

#[test]
fn baltop_shows_one_player_and_a_shared_place() {
    for (rows, shown) in [
        (vec![account("Bob", 1)], "#1 **Bob** · 1 chip"),
        (
            vec![
                account("Steve", 1_250),
                account("Alex", 40_000),
                account("Bob", 1_250),
            ],
            "#1 **Alex** · 40,000 chips\n#2 **Bob** · 1,250 chips\n#2 **Steve** · 1,250 chips",
        ),
    ] {
        let (mut core, now) = chips_core(on(), &["Steve", "Alex", "Bob"], rows, &[]);
        let (_, sections) = board(&mut core, "baltop", now);
        assert_eq!(plain_places(&sections[1]), shown);
    }
}
