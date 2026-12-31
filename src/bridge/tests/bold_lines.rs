// The line of each command in the bridge channel, with its bold parts, as
// docs/standards/answers.md gives them. The game gets the same line without them, and
// live_answers.rs has the answers whose text differs there.
use super::auto_ranks::rule;
use super::bestiary::families;
use super::chips::{account, chips_core, on};
use super::coleweight::{at_place, coleweight};
use super::coleweight_gains::Days;
use super::coleweight_ranks::{placed, with_coleweight};
use super::coleweight_rounds::weights;
use super::competition_standings::signed_up;
use super::competition_world::{World, november};
use super::dice_rolls::{count, dice_core, dice_kept, side};
use super::fun::{fun_core, steve_types};
use super::market_prices::{answered_by, prices_core, recorded};
use super::next_ranks::{answered, member_start, start, with_guild_data};
use super::profile_lookups::coins;
use super::skyblock_lookups::{HYPIXEL_EMPTY_PROFILE, HYPIXEL_MEMBER_PROFILES, MOJANG_POLARBLUNK};
use super::*;

// The text of an answer, with its small line.
pub(super) fn last_post(actions: &[Action]) -> String {
    let mut posts = actions.iter().filter_map(|action| match action {
        Action::PostChat(ChatPost {
            lines: RelayedLines::Card(card),
            ..
        }) => Some(card.sections[1..].join("\n")),
        _ => None,
    });
    posts.next_back().expect("a post")
}

// The starts of the lines that Pridge redraws by their exact shape. It takes any other line with a
// colon and a space for a Discord message.
const PRIDGE_SHAPES: [&str; 3] = ["F3 data for ", "Trophy fish for ", "Bazaar data for "];

fn assert_shown(core: &mut Core, actions: Vec<Action>, now: Instant, expected: &str) {
    let redrawn = PRIDGE_SHAPES
        .iter()
        .any(|start| expected.starts_with(start));
    assert_eq!(expected.contains(": "), redrawn, "{expected}");
    let actions = shown_over_time(core, actions, now);
    assert_eq!(last_post(&actions), expected);
    let game = expected.replace("**", "").replace('\\', "");
    assert_eq!(sends(actions).last(), Some(&gc(&game)));
}

#[test]
fn a_lookup_shows_the_player_and_the_result_in_bold() {
    for (command, profiles, expected) in [
        (
            "skills",
            HYPIXEL_MEMBER_PROFILES,
            "**PolarBlunk** (Apple) skill average **55.7**, Farming 60, Mining 60, Combat 60, Foraging 57, Fishing 50, Enchanting 60, Alchemy 50, Carpentry 50, Taming 60, Hunting 50",
        ),
        (
            "catacombs",
            HYPIXEL_MEMBER_PROFILES,
            "**PolarBlunk** (Apple) Catacombs **40.3**, 8,322 secrets (1.3 per run), class average 34.2, Healer 32, Mage 33, Berserk 35, Archer 34, Tank 37",
        ),
        (
            "slayer",
            HYPIXEL_MEMBER_PROFILES,
            "**PolarBlunk** (Apple) slayers, Zombie **9** (1.4M XP), Spider **9** (3.5M XP), Wolf **8** (817.8K XP), Enderman **8** (678.8K XP), Blaze **6** (33.6K XP), Vampire **5** (13K XP)",
        ),
        (
            "bestiary",
            HYPIXEL_MEMBER_PROFILES,
            "**PolarBlunk** (Apple) bestiary milestone **371**, counting claimed rewards",
        ),
        (
            "f3",
            HYPIXEL_MEMBER_PROFILES,
            "F3 data for **PolarBlunk** (Apple): Completions: **225** \\| Fastest time: **2m 18s** \\| Fastest time (S): **4m 24s** \\| Fastest time (S+): none",
        ),
        (
            "kuudra",
            HYPIXEL_MEMBER_PROFILES,
            "**PolarBlunk** (Apple) **639** Kuudra runs, Basic 34, Hot 133, Burning 2, Fiery 50, Infernal 420",
        ),
        (
            "trophyfish",
            HYPIXEL_MEMBER_PROFILES,
            "Trophy fish for **PolarBlunk** (Apple): Total: **23515** \\| Bronze: 18/18 \\| Silver: 18/18 \\| Gold: 18/18 \\| Diamond: 17/18",
        ),
        (
            "essence",
            HYPIXEL_MEMBER_PROFILES,
            "**PolarBlunk** (Apple) essence, Undead **106,525**, Crimson **75,214**, Wither **31,749**, Safari **20,391**, Ice **9,891**, Diamond **8,396**, Gold **6,036**, Spider **110**, Dragon **10**",
        ),
        (
            "purse",
            HYPIXEL_MEMBER_PROFILES,
            "**PolarBlunk** (Apple) purse **3.9B** coins, bank **1B**, personal bank **1.1B**",
        ),
        (
            "m7",
            HYPIXEL_EMPTY_PROFILE,
            "PolarBlunk (Cucumber) has no M7 completions.",
        ),
        (
            "bestiary",
            HYPIXEL_EMPTY_PROFILE,
            "PolarBlunk (Cucumber) has claimed no bestiary milestone.",
        ),
    ] {
        let (mut core, now) = ready_core_with(knows_steve());
        let mut actions = core.handle(steve_types(&format!("!{command} PolarBlunk")), now);
        if command == "bestiary" {
            actions.extend(core.handle(families(), now));
        }
        let name = Fetch::UuidOfName("polarblunk".into());
        actions.extend(core.handle(fetched(name, MOJANG_POLARBLUNK), now));
        let fetch = Fetch::Profiles(POLARBLUNK);
        actions.extend(core.handle(fetched(fetch, profiles), now));
        assert_shown(&mut core, actions, now, expected);
    }
}

#[test]
fn a_price_shows_the_item_and_the_prices_in_bold() {
    for (command, expected) in [
        (
            "!bz booster cookie",
            "Bazaar data for **Booster Cookie**: insta-buy: **13.3M**, insta-sell: **13M**",
        ),
        ("!ah hyperion", "Lowest BIN for **Hyperion** is **499M**"),
        (
            "!ah no such thing",
            "No item has that name. Check the spelling.",
        ),
    ] {
        let (mut core, now) = prices_core(settings());
        let (actions, _) = answered_by(&mut core, steve_types(command), now, recorded);
        assert_shown(&mut core, actions, now, expected);
    }
}

#[test]
fn a_fun_command_shows_who_asked_and_the_outcome_in_bold() {
    let normal = |rolled| side(Dice::Normal, rolled);
    for (script, command, expected) in [
        (vec![(2, 0)], "!coinflip", "**Steve** flipped **heads**."),
        (
            vec![(2, 0)],
            "!pick Dungeons, Slayer",
            "**Steve**, I pick **Dungeons**.",
        ),
        (
            vec![(2, 0)],
            "!pick Really?, Slayer",
            "**Steve**, I pick **Really?**",
        ),
        (
            normal(3),
            "!dice",
            "**Steve** rolled a **3** on the Archfiend Dice, **-40** health.",
        ),
        (
            normal(6),
            "!dice",
            "**Steve** rolled a **6** on the Archfiend Dice and won **15M** coins, on their first roll ever!",
        ),
        (
            normal(7),
            "!dice",
            "**Steve** rolled a **7** on the Archfiend Dice and won their first **Archfiend Dye** on \
             their first roll ever!",
        ),
        (
            vec![],
            "!pick",
            "Steve, give me at least two things to pick from, like !pick Dungeons, Slayer.",
        ),
    ] {
        let (mut core, now) = fun_core(settings(), &script);
        let actions = core.handle(steve_types(command), now);
        assert_shown(&mut core, actions, now, expected);
    }
}

#[test]
fn the_dice_stats_show_the_profit_and_the_place_in_bold_and_the_board_its_names() {
    let members = ["Steve", "Alex", "Bob"];
    let rows = || {
        vec![
            count("Steve", Dice::Normal, 200, 8),
            count("Alex", Dice::Normal, 40, 0),
            count("Bob", Dice::Normal, 7, 0),
        ]
    };
    for (command, expected) in [
        (
            "!dice stats Alex",
            "**Alex** **down 26.7M** coins, 40 rolls, no sixes, no dyes, place **2** of 2",
        ),
        (
            "!dice stats Bob",
            "**Bob** **down 4.7M** coins, 7 rolls, no sixes, no dyes, 3 more rolls for a place",
        ),
        (
            "!dice top",
            "Top dice profit, #1 **Steve** down 13.3M, #2 **Alex** down 26.7M, everyone down 44.7M",
        ),
    ] {
        let (mut core, now) = dice_core(&members, dice_kept(&members, rows()), &[]);
        let actions = core.handle(steve_types(command), now);
        assert_shown(&mut core, actions, now, expected);
    }
}

#[test]
fn a_chips_command_shows_the_players_and_the_number_in_bold() {
    for (script, command, expected) in [
        (vec![], "!balance", "**Steve** has **500** chips."),
        (
            vec![],
            "!daily",
            "**Steve** got **250** chips, and now has 750.",
        ),
        (
            vec![(2, 0)],
            "!bet flip 100",
            "**Steve** flipped **heads** and won **100** chips, and now has 600.",
        ),
        (
            vec![(2, 1)],
            "!bet flip 1",
            "**Steve** flipped **tails** and lost **1** chip, and now has 499.",
        ),
        (
            vec![(6, 2), (6, 0), (6, 2)],
            "!slots 100",
            "**Steve** spun **Gold**, **Coal**, **Gold** and got the bet back, and now has 500.",
        ),
        (
            vec![],
            "!pay Bob 200",
            "**Steve** paid **Bob** **200** chips, and now has 300.",
        ),
        (
            vec![],
            "!baltop",
            "Most chips of those who used them, #1 **Alex** 40K",
        ),
    ] {
        let rows = vec![account("Alex", 40_000)];
        let (mut core, now) = chips_core(on(), &["Steve", "Alex", "Bob"], rows, &script);
        let actions = core.handle(steve_types(command), now);
        assert_shown(&mut core, actions, now, expected);
    }
}

#[test]
fn a_coleweight_board_shows_only_the_names_in_bold() {
    let mut days = Days::new();
    days.round(0, weights(&[(ALEX, 100.0), (BOB, 50.0)]));
    days.round(1, weights(&[(ALEX, 101.5), (BOB, 50.0)]));
    for (command, expected) in [
        (
            "!cw top",
            "Top coleweight, #1 **Alex** 101.5, #2 **Bob** 50",
        ),
        ("!cw week", "Top coleweight (7d), #1 **Alex** +1.5 (1d)"),
        ("!cw month", "Top coleweight (30d), #1 **Alex** +1.5 (1d)"),
    ] {
        days.at += Duration::from_secs(10);
        let actions = days.core.handle(steve_types(command), days.at);
        assert_shown(&mut days.core, actions, days.at, expected);
    }
}

fn competition_line(world: &mut World) -> String {
    let (line, post) = competition_texts(world);
    assert_eq!(line, post.replace("**", ""));
    post
}

// The line in the game, and the text in the bridge channel.
fn competition_texts(world: &mut World) -> (String, String) {
    world.wait(10);
    world.lines.clear();
    world.others = world.handle(line("Guild > [VIP] Bob [Member]: !comp"));
    world.wait(5);
    let post = last_post(&world.others);
    assert_eq!(world.lines.len(), 1, "{:?}", world.lines);
    let line = world.lines[0].clone();
    assert!(!line.contains(": "), "{line}");
    (line, post)
}

#[test]
fn a_competition_shows_its_start_or_the_names_of_the_first_in_bold() {
    let mut world = signed_up("bold-competition", &["Alex", "Bob"]);
    assert_eq!(
        competition_texts(&mut world),
        (
            "Winter Rush starts in 11h 59m. 2 members have signed up. Sign up with !comp join.".into(),
            "**Winter Rush** starts <t:1700092800:R>. 2 members have signed up. Sign up with !comp join.".into()
        )
    );
    world.go_to(november(16, 0, 10));
    assert_eq!(
        competition_texts(&mut world),
        (
            "Nobody who signed up for Winter Rush has gained coleweight yet. It ends in 2d 23h.".into(),
            "Nobody who signed up for Winter Rush has gained coleweight yet. It ends <t:1700352000:R>.".into()
        )
    );
    world.weigh(&[(ALEX, 102.0), (BOB, 105.5)]);
    world.go_to(november(17, 0, 10));
    assert_eq!(
        competition_texts(&mut world),
        (
            "Winter Rush, #1 Bob +5.5, #2 Alex +2, ends in 1d 23h".into(),
            "Winter Rush, #1 **Bob** +5.5, #2 **Alex** +2, ends <t:1700352000:R>".into()
        )
    );
    world.lines.clear();
    world.go_to(november(19, 0, 10));
    let result = "Winter Rush is over, #1 Bob +5.5, #2 Alex +2";
    assert!(
        world.lines.iter().any(|line| line == result),
        "{:?}",
        world.lines
    );
    assert_eq!(
        competition_line(&mut world),
        "Winter Rush is over, #1 **Bob** +5.5, #2 **Alex** +2"
    );
}

#[test]
fn an_unknown_purse_and_a_hidden_bank_are_plain() {
    for (purse, bank, expected) in [
        (
            None,
            Some(850_000_000.0),
            "**PolarBlunk** (Apple) purse unknown, bank **850M** coins",
        ),
        (
            Some(12_400_000.0),
            None,
            "**PolarBlunk** (Apple) purse **12.4M** coins, bank hidden",
        ),
    ] {
        let (mut core, now) = ready_core_with(knows_steve());
        let mut actions = core.handle(steve_types("!purse PolarBlunk"), now);
        let name = Fetch::UuidOfName("polarblunk".into());
        actions.extend(core.handle(fetched(name, MOJANG_POLARBLUNK), now));
        let profiles = coins(purse, bank, None);
        let fetch = Fetch::Profiles(POLARBLUNK);
        actions.extend(core.handle(fetched(fetch, &profiles), now));
        assert_shown(&mut core, actions, now, expected);
    }
}

#[test]
fn the_result_of_a_competition_shows_one_member_and_the_note_about_unread_ones() {
    let mut world = signed_up("bold-result-with-note", &["Alex", "Bob"]);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 101.0)]);
    world.go_to(november(18, 12, 0));
    world.forget();
    world.down_until(november(19, 1, 1));
    world.go_to(november(19, 2, 0));
    assert_eq!(
        competition_texts(&mut world),
        (
            "Winter Rush is over, #1 Alex +1. Hybridge couldn't read 2 members at the end.".into(),
            "Winter Rush is over, #1 **Alex** +1\n-# Hybridge couldn't read 2 members at the end, so their last good reads count.".into()
        )
    );
}

#[test]
fn members_with_the_same_gain_share_a_place_in_the_line_of_a_competition() {
    let mut world = signed_up("shared-place-competition", &["Alex", "Bob"]);
    world.go_to(november(16, 0, 10));
    world.weigh(&[(ALEX, 102.0), (BOB, 102.0)]);
    world.go_to(november(17, 0, 10));
    assert_eq!(
        competition_texts(&mut world),
        (
            "Winter Rush, #1 Alex +2, #1 Bob +2, ends in 1d 23h".into(),
            "Winter Rush, #1 **Alex** +2, #1 **Bob** +2, ends <t:1700352000:R>".into()
        )
    );
}

#[test]
fn nextrank_shows_the_member_the_rank_and_the_own_values_in_bold() {
    let elite = rule("Elite", Some(50_000), Some(300), Some(200));
    let expected = "**Alex**'s next rank is **Elite**, with SkyBlock level **188** of 200, \
                    **231** of 300 days in the guild, and **60,000** of 50,000 guild experience \
                    in 7 days.";
    let highest = "**Alex** has the rank **Member**, and automatic ranks give no higher one.";
    for (rules, expected) in [
        (vec![member_start(), elite], expected),
        (vec![member_start()], highest),
    ] {
        let (mut core, now) = with_guild_data(start(rules));
        let event = line("Guild > [MVP+] Alex [Member]: !nextrank");
        let actions = answered(&mut core, event, 18_850, now);
        assert_shown(&mut core, actions, now, expected);
    }
}

#[test]
fn nextrank_shows_the_own_global_place_in_bold_and_not_the_one_it_needs() {
    let rules = vec![member_start(), placed("Elite", 5)];
    let (mut core, now) = with_guild_data(with_coleweight(start(rules)));
    let mut actions = core.handle(line("Guild > [MVP+] Alex [Member]: !nextrank"), now);
    actions.extend(core.handle(fetched(coleweight(ALEX), &at_place(17_745)), now));
    let expected =
        "**Alex**'s next rank is **Elite**, with coleweight place **17,745** (needs the top 5).";
    assert_shown(&mut core, actions, now, expected);
}
