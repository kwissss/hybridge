// The line of each command in the bridge channel, with its bold parts, as
// docs/standards/answers.md gives them. The game gets the same line without them.
use super::auto_ranks::rule;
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
use super::skyblock_events::ELECTION;
use super::skyblock_lookups::{HYPIXEL_EMPTY_PROFILE, HYPIXEL_MEMBER_PROFILES, MOJANG_POLARBLUNK};
use super::*;

fn last_post(actions: &[Action]) -> &str {
    let mut posts = actions.iter().filter_map(|action| match action {
        Action::PostChat(ChatPost {
            lines: RelayedLines::Card(card),
            ..
        }) => card.sections.last(),
        _ => None,
    });
    posts.next_back().expect("a post")
}

fn assert_shown(core: &mut Core, actions: Vec<Action>, now: Instant, expected: &str) {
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
            "Skill average for **PolarBlunk** (Apple) is **55.7**, with Farming 60, Mining 60, Combat 60, Foraging 57, Fishing 50, Enchanting 60, Alchemy 50, Carpentry 50, Taming 60 and Hunting 50.",
        ),
        (
            "catacombs",
            HYPIXEL_MEMBER_PROFILES,
            "Catacombs level for **PolarBlunk** (Apple) is **40**, with 8,322 secrets, class average 34.2, Healer 32, Mage 33, Berserk 35, Archer 34 and Tank 37.",
        ),
        (
            "slayer",
            HYPIXEL_MEMBER_PROFILES,
            "Slayer levels for **PolarBlunk** (Apple) are Zombie **9** (1.4M XP), Spider **9** (3.5M XP), Wolf **8** (817.8K XP), Enderman **8** (678.8K XP), Blaze **6** (33.6K XP) and Vampire **5** (13K XP).",
        ),
        (
            "bestiary",
            HYPIXEL_MEMBER_PROFILES,
            "Bestiary milestone for **PolarBlunk** (Apple) is **371**, counting claimed rewards.",
        ),
        (
            "f3",
            HYPIXEL_MEMBER_PROFILES,
            "F3 data for **PolarBlunk** (Apple): Completions: **225** \\| Fastest time: **2m 18s** \\| Fastest time (S): **4m 24s** \\| Fastest time (S+): none",
        ),
        (
            "kuudra",
            HYPIXEL_MEMBER_PROFILES,
            "Kuudra runs for **PolarBlunk** (Apple) are Basic **34**, Hot **133**, Burning **2**, Fiery **50** and Infernal **420**.",
        ),
        (
            "trophyfish",
            HYPIXEL_MEMBER_PROFILES,
            "Trophy fish for **PolarBlunk** (Apple): Total: **23515** \\| Bronze: 18/18 \\| Silver: 18/18 \\| Gold: 18/18 \\| Diamond: 17/18",
        ),
        (
            "essence",
            HYPIXEL_MEMBER_PROFILES,
            "Essence for **PolarBlunk** (Apple) is Undead **106,525**, Crimson **75,214**, Wither **31,749**, Safari **20,391**, Ice **9,891**, Diamond **8,396**, Gold **6,036**, Spider **110** and Dragon **10**.",
        ),
        (
            "purse",
            HYPIXEL_MEMBER_PROFILES,
            "**PolarBlunk** (Apple) has **3.9B** coins in the purse, **1B** in the bank and **1.1B** in the personal bank.",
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
fn the_mayor_and_the_minister_show_in_bold_without_their_perks() {
    // Hypixel's chat changes "EZPZ", and a changed line has no bold.
    let election = ELECTION.replace("EZPZ", "Prospection");
    let (mut core, now) = settled_core_with(knows_steve());
    let mut actions = core.handle(steve_types("!mayor"), now);
    actions.extend(core.handle(fetched(Fetch::Election, &election), now));
    let expected = "Mayor **Paul** with Marauder, Prospection and Benediction, minister **Diana** \
                    with Mythological Ritual.";
    assert_shown(&mut core, actions, now, expected);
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
            "**Steve** rolled a **6** on the Archfiend Dice and won **15M** coins!",
        ),
        (
            normal(7),
            "!dice",
            "**Steve** rolled a **7** on the Archfiend Dice and won an **Archfiend Dye**!",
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
            "**Alex** is **down 26.7M** coins after 40 rolls, with no sixes and no dyes, place **2** of 2.",
        ),
        (
            "!dice stats Bob",
            "**Bob** is **down 4.7M** coins after 7 rolls, with no sixes and no dyes, 3 more rolls for a place.",
        ),
        (
            "!dice top",
            "The dice board starts with **Steve** down 13.3M coins and **Alex** down 26.7M coins. Everyone together is down 44.7M coins.",
        ),
    ] {
        let (mut core, now) = dice_core(&members, dice_kept(&members, rows()), &[]);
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
            "The coleweight leaderboard starts with **Alex** at 101.5 and **Bob** at 50.",
        ),
        (
            "!cw week",
            "The top coleweight gain of the last 7 days is 1.5 by **Alex** in 1 day.",
        ),
    ] {
        days.at += Duration::from_secs(10);
        let actions = days.core.handle(steve_types(command), days.at);
        assert_shown(&mut days.core, actions, days.at, expected);
    }
}

fn competition_line(world: &mut World) -> String {
    world.wait(10);
    world.lines.clear();
    world.others = world.handle(line("Guild > [VIP] Bob [Member]: !comp"));
    world.wait(5);
    let post = last_post(&world.others).to_string();
    assert_eq!(world.lines, [post.replace("**", "")]);
    post
}

#[test]
fn a_competition_shows_its_start_or_the_names_of_the_first_in_bold() {
    let mut world = signed_up("bold-competition", &["Alex", "Bob"]);
    assert_eq!(
        competition_line(&mut world),
        "**Winter Rush** starts in **11h 59m**. 2 members have signed up. Sign up with !comp join."
    );
    world.go_to(november(16, 0, 10));
    assert_eq!(
        competition_line(&mut world),
        "Nobody who signed up for Winter Rush has gained coleweight yet. It ends in 2d 23h."
    );
    world.weigh(&[(ALEX, 102.0), (BOB, 105.5)]);
    world.go_to(november(17, 0, 10));
    assert_eq!(
        competition_line(&mut world),
        "The first in Winter Rush are **Bob** with 5.5 and **Alex** with 2. It ends in 1d 23h."
    );
    world.lines.clear();
    world.go_to(november(19, 0, 10));
    let result = "Winter Rush is over. The first 2 are Bob with 5.5 and Alex with 2.";
    assert!(
        world.lines.iter().any(|line| line == result),
        "{:?}",
        world.lines
    );
    assert_eq!(
        competition_line(&mut world),
        "Winter Rush is over. The first 2 are **Bob** with 5.5 and **Alex** with 2."
    );
}

#[test]
fn nextrank_shows_the_member_the_rank_and_the_own_values_in_bold() {
    let elite = rule("Elite", Some(50_000), Some(300), Some(200));
    let expected = "**Alex**'s next rank is **Elite**, with SkyBlock level **188** of 200, \
                    **231** of 300 days in the guild and **60,000** of 50,000 guild experience \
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
