// The rows of worst_names.rs for the other commands.
use super::accounts::{code_of, link_slash};
use super::auto_ranks::rule;
use super::bingo::{bingo, event};
use super::board_lines::{DAY, SINCE_MIDNIGHT, competition, gains, high};
use super::chips::{account, chips_core, on};
use super::coleweight_next_rank_lines::{climbing, level_and_place_read};
use super::coleweight_top::guild_of_13_named;
use super::commissions::did;
use super::dice_rolls::{count, dice_core, dice_kept, side};
use super::fun::numbers;
use super::garden::{garden, garden_of};
use super::guild_by_name::named;
use super::guild_of::guild;
use super::next_rank_old_names::list_shows_old_steve;
use super::player_links::{directory_knows, link, uuid_for};
use super::seen::{OFFLINE, in_skyblock};
use super::worst_name_profiles::asks;
use super::worst_names::{Asked, Row, longest_competition, members_of, types};
use super::worst_profile::{PROFILE_ID, profiles};
use super::*;

fn known(player: &str) -> Kept {
    Kept {
        player_names: directory_knows(&[player]),
        ..Kept::default()
    }
}

// The dice of the core give these numbers.
fn fun(player: &str, command: &str, script: &[(u32, u32)]) -> Asked {
    let (core, now) = settled_core_with((settings(), known(player), numbers(script)));
    (core, now, vec![types(player, command)])
}

// The player rolls this side: a six after many rolls, the first Archfiend Dye, or no win.
fn roll(player: &str, rolled: u32) -> Asked {
    let row = DiceCount {
        dry: 12_345,
        longest_dry: 12_345,
        ..count(player, Dice::High, 1_234_567, 0)
    };
    let kept = dice_kept(&[player], vec![row]);
    let (core, now) = dice_core(&[player], kept, &side(Dice::High, rolled));
    (core, now, vec![types(player, "!dice high")])
}

// Each of the five has lost over 100 billion coins.
fn dice(player: &str, command: &str) -> Asked {
    let name = members_of(player);
    let names: Vec<String> = (9..=13).map(name).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let rows = (names.iter().zip(0..))
        .map(|(name, less)| count(name, Dice::High, 15_401 - less * 100, 0))
        .collect();
    let (core, now) = dice_core(&names, dice_kept(&names, rows), &[]);
    (core, now, vec![types(player, command)])
}

// Each of the five has over 100 billion chips, and the numbers of the games come from the script.
fn chips(player: &str, command: &str, script: &[(u32, u32)]) -> Asked {
    let name = members_of(player);
    let names: Vec<String> = (9..=13).map(name).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let rows = (names.iter().zip(0..))
        .map(|(name, more)| account(name, 123_456_789_012 + more * 1_000_000_000))
        .collect();
    let (core, now) = chips_core(on(), &names, rows, script);
    (core, now, vec![types(player, command)])
}

// The last day has ended, and the result waits for the last reads.
fn result_to_come(player: &str) -> Asked {
    let (core, now, events) = competes(player, "!comp", |_, one, _| {
        one.first -= DAY * 29;
        one.last -= DAY * 29;
    });
    let midnight = now + (DAY - SINCE_MIDNIGHT);
    (core, midnight + Duration::from_secs(60), events)
}

fn status_of(player: &str) -> Fetch {
    Fetch::OnlineStatus(uuid_for(player))
}

// Steve asks, because a player who writes in guild chat is online.
fn asks_for(player: &str) -> Event {
    types("Steve", &format!("!seen {player}"))
}

fn seen(player: &str, answers: Vec<Event>) -> Asked {
    let kept = Kept {
        player_names: directory_knows(&["Steve", player]),
        ..Kept::default()
    };
    let (core, now) = settled_core_with(kept);
    let events = std::iter::once(asks_for(player)).chain(answers).collect();
    (core, now, events)
}

fn seen_in_guild(player: &str) -> Asked {
    let (core, now, mut events) = seen(player, vec![fetched(status_of(player), OFFLINE)]);
    events.insert(0, line(&format!("Guild > {player} joined.")));
    (core, now, events)
}

fn seen_before(player: &str) -> Asked {
    let online = fetched(status_of(player), &in_skyblock("dynamic"));
    let (mut core, now, events) = seen(player, vec![online]);
    for event in events {
        let actions = core.handle(event, now);
        sends_over_time(&mut core, actions, now);
    }
    let later = now + Duration::from_secs(14 * 60);
    (core, later, vec![asks_for(player)])
}

fn commissions(player: &str) -> Asked {
    let (core, now) = settled_core_with(known(player));
    let answer = fetched(Fetch::Player(uuid_for(player)), &did(123_456_789));
    (core, now, vec![types(player, "!commissions"), answer])
}

// The guild and the rank have a name of 32 characters.
fn in_a_guild(player: &str) -> Asked {
    let (core, now) = settled_core_with(Kept {
        player_names: directory_knows(&["Steve", player]),
        ..Kept::default()
    });
    let uuid = uuid_for(player);
    let wide = "W".repeat(32);
    let member = format!(r#"{{"uuid":"{uuid}","rank":"{wide}","joined":1400000000000}}"#);
    let answer = fetched(Fetch::GuildOf(uuid), &guild(&wide, 125, &member));
    let asks = types("Steve", &format!("!guildof {player}"));
    (core, now, vec![asks, answer])
}

// The name and the tag of the guild have 32 characters, and the player is its Guild Master.
fn a_named_guild(player: &str) -> Asked {
    let (core, now) = settled_core_with(Kept {
        player_names: directory_knows(&["Steve", player]),
        ..Kept::default()
    });
    let wide = "W".repeat(32);
    let body = named(&wide, &wide, 1_400_000_000_000, 125).to_string();
    let body = body.replace(STEVE.as_str(), uuid_for(player).as_str());
    let answer = fetched(Fetch::GuildByName(wide.clone()), &body);
    let asks = types("Steve", &format!("!guild {wide}"));
    (core, now, vec![asks, answer])
}

// The numbers are far above those of any player.
fn a_garden(player: &str) -> Asked {
    let body = garden(9_999_999_999, 123_456_789, 1_234_567);
    let answers = vec![profiles(), fetched(garden_of(PROFILE_ID), &body)];
    asks(player, "!garden", answers)
}

// Discord allows 32 characters.
const LONGEST_USERNAME: &str = "wwwwwwwwwwwwwwwwwwwwwwwwwwwwww_9";

// The numbers are far above those of any player.
fn a_bingo(player: &str) -> Asked {
    let events: Vec<_> = (0..1_234).map(|key| (key, 100_000, 20)).collect();
    let answers = vec![
        fetched(Fetch::Bingo(POLARBLUNK), &bingo(&events)),
        fetched(Fetch::BingoEvent, &event()),
    ];
    asks(player, "!bingo", answers)
}

fn linked(player: &str) -> Asked {
    let (mut core, now) = settled_core_with(known(player));
    let mut asks = link_slash(7, "t1", &[""]);
    if let Event::SlashCommand(slash) = &mut asks {
        slash.author.username = LONGEST_USERNAME.into();
    }
    let code = code_of(&core.handle(asks, now));
    (core, now, vec![types(player, &format!("!link {code}"))])
}

fn unlinked(player: &str) -> Asked {
    let kept = Kept {
        links: vec![link(7, player)],
        ..known(player)
    };
    let (core, now) = settled_core_with(kept);
    (core, now, vec![types(player, "!unlink")])
}

fn boop(player: &str) -> Asked {
    let (core, now) = settled_core_with(known(player));
    let booped = line(&format!("To [MVP+] {player}: Boop!"));
    let question = types(player, &format!("!boop {player}"));
    (core, now, vec![question, booped])
}

// The first four members have a high Coleweight. The fifth one's has no comma, so it could join a
// name of digits to an IP address.
fn weights(player: &str) -> Asked {
    let (core, now) = guild_of_13_named(members_of(player), |_, kept| {
        let rows = kept.coleweight.profiles[8..].iter_mut();
        for (row, weight) in rows.zip([727.59, 100_002.5, 110_002.75, 120_003.0, 130_003.25]) {
            row.weight = weight;
        }
    });
    (core, now, vec![types(player, "!cw top")])
}

fn gain_board(player: &str, command: &str, days: u32) -> Asked {
    let (core, now) = guild_of_13_named(members_of(player), |members, kept| {
        kept.coleweight.gains = gains(members, wall(0) - DAY * days);
    });
    (core, now, vec![types(player, command)])
}

// The guild has one competition with the longest name, after this change to it.
fn competes(
    player: &str,
    command: &str,
    change: fn(&[PlayerUuid], &mut Competition, &mut Kept),
) -> Asked {
    let midnight = wall(0) - SINCE_MIDNIGHT;
    let (core, now) = guild_of_13_named(members_of(player), |members, kept| {
        let mut planned = Competition {
            name: longest_competition(),
            ..competition(members, midnight, 30)
        };
        change(members, &mut planned, kept);
        kept.competitions = vec![planned];
    });
    (core, now, vec![types(player, command)])
}

// The next rank asks for all four conditions, and the player meets none.
fn next_rank(player: &str) -> Asked {
    let elite = RankRule {
        global_place: Some(5),
        ..rule("Elite", Some(1_000_000), Some(1_000), Some(400))
    };
    let (core, now) = climbing(player, "Elite", vec![elite]);
    let mut events = vec![types(player, "!nextrank")];
    events.extend(level_and_place_read());
    (core, now, events)
}

fn next_rank_behind_an_old_name(player: &str) -> Asked {
    let (core, now) = list_shows_old_steve(player);
    (
        core,
        now,
        vec![types("Bob", &format!("!nextrank {player}"))],
    )
}

pub(super) const ROWS: &[Row] = &[
    ("nextrank", next_rank, &["{player}'s next rank is Elite, "]),
    (
        "nextrank",
        next_rank_behind_an_old_name,
        &[
            "Hybridge can't tell yet whether {player} is in the guild. Try again after their next login to Hypixel.",
        ],
    ),
    (
        "coleweighttop",
        weights,
        &[
            "Top Coleweight, #1 {player} ",
            " 130,003.25, #2 {12} ",
            " 120,003, #3 {11} ",
            " 110,002.75, #4 {10} ",
            " 100,002.5, #5 {9} ",
            " 727.59",
        ],
    ),
    (
        "coleweighttop",
        |player| gain_board(player, "!cw week", 6),
        &[
            "Top Coleweight (7d), #1 {player} +130,003.25 (6d), #2 {12} +120,003 (6d), #3 {11} +110,002.75 (6d), #4 {10} +100,002.5 (6d), #5 {9} +90,002.25 (6d)",
        ],
    ),
    (
        "coleweighttop",
        |player| gain_board(player, "!cw month", 29),
        &[
            "Top Coleweight (30d), #1 {player} +130,003.25 (29d), #2 {12} +120,003 (29d), #3 {11} +110,002.75 (29d), #4 {10} +100,002.5 (29d), #5 {9} +90,002.25 (29d)",
        ],
    ),
    // The longest name of a competition does not fit in the next five, so they show its start.
    (
        "competition",
        |player| {
            competes(player, "!comp", |_, one, _| {
                one.first += DAY * 30;
                one.last += DAY * 30;
                one.stage = Stage::Planned;
                one.sign_up_until = Some(one.last);
            })
        },
        &[
            "🎄… starts in 29d 1h. 13 members have signed up. Sign up with !comp join by the end of 2024-01-12 UTC.",
        ],
    ),
    (
        "competition",
        |player| competes(player, "!comp", |_, one, _| one.sign_ups.clear()),
        &[
            "Nobody has signed up for 🎄",
            "🎄… yet. It ends in 29d 1h. Sign up with !comp join.",
        ],
    ),
    (
        "competition",
        |player| {
            competes(player, "!comp", |_, one, _| {
                one.sign_ups.clear();
                one.sign_up_until = Some(one.last);
            })
        },
        &[
            "Nobody has signed up for 🎄",
            "🎄… yet. It ends in 29d 1h. Sign up with !comp join by the end of 2023-12-13 UTC.",
        ],
    ),
    (
        "competition",
        |player| competes(player, "!comp", |_, _, _| {}),
        &[
            "Nobody who signed up for 🎄",
            "🎄… has gained Coleweight yet. It ends in 29d 1h.",
        ],
    ),
    (
        "competition",
        |player| {
            competes(player, "!comp leave", |_, one, _| {
                one.sign_up_until = Some(one.first - DAY)
            })
        },
        &[
            "{player} is no longer signed up for 🎄",
            "🎄…, and can't sign up again, because sign-ups are closed.",
        ],
    ),
    (
        "competition",
        |player| {
            competes(player, "!comp", |members, one, kept| {
                kept.coleweight.gains = gains(members, one.first);
            })
        },
        &[
            "{competition}, #1 {player} +130,003.25",
            ", ends in 29d 1h",
            "{short}, #2 {12} +120,003, ends in 29d 1h",
        ],
    ),
    (
        "competition",
        result_to_come,
        &["{competition} is over. The result comes within an hour."],
    ),
    (
        "competition",
        |player| {
            competes(player, "!comp", |members, one, _| {
                one.first -= DAY * 30;
                one.last -= DAY * 30;
                one.stage = Stage::Ended;
                one.unread = 125;
                one.standings = members.iter().copied().zip((1..).map(high)).collect();
            })
        },
        &[
            "{competition} is over, #1 {player} +130,003.25",
            "{short}, #2 {12} +120,003",
        ],
    ),
    (
        "competition",
        |player| {
            competes(player, "!comp", |members, one, _| {
                one.first -= DAY * 30;
                one.last -= DAY * 30;
                one.stage = Stage::Ended;
                one.standings = members.iter().map(|uuid| (*uuid, 0.0)).collect();
            })
        },
        &["{competition} is over. Nobody who signed up gained Coleweight."],
    ),
    (
        "competition",
        |player| competes(player, "!comp join", |_, one, _| one.sign_ups.clear()),
        &["{player} signed up for {competition}. It ends in 29d 1h."],
    ),
    (
        "competition",
        |player| competes(player, "!comp join", |_, _, _| {}),
        &["{player} is already signed up for {competition}."],
    ),
    (
        "competition",
        |player| competes(player, "!comp leave", |_, _, _| {}),
        &["{player} is no longer signed up for {competition}."],
    ),
    (
        "competition",
        |player| competes(player, "!comp leave", |_, one, _| one.sign_ups.clear()),
        &["{player} isn't signed up for {competition}."],
    ),
    (
        "competition",
        |player| {
            competes(player, "!comp join", |_, one, _| {
                one.sign_ups.clear();
                one.sign_up_until = Some(one.first - DAY);
            })
        },
        &["Sign-ups for {competition} closed at the end of 2023-11-13 UTC."],
    ),
    (
        "competition",
        |player| {
            competes(player, "!comp join", |members, one, _| {
                one.removed_players = members.iter().copied().collect()
            })
        },
        &["{player} was removed from {competition}. Ask an admin to change that."],
    ),
    (
        "seen",
        |player| {
            seen(
                player,
                vec![fetched(status_of(player), &in_skyblock("dynamic"))],
            )
        },
        &["{player} is currently online in SkyBlock (Private Island)"],
    ),
    (
        "seen",
        seen_before,
        &["{player} was online 14 minutes ago in SkyBlock (Private Island)"],
    ),
    (
        "seen",
        |player| {
            let offline = fetched(status_of(player), OFFLINE);
            let logout = r#"{"success":true,"player":{"lastLogout":1400000000000}}"#;
            seen(
                player,
                vec![offline, fetched(Fetch::Player(uuid_for(player)), logout)],
            )
        },
        &["{player} was last logged out 3472d 5h ago on 2014-05-13 16:53 UTC"],
    ),
    ("seen", seen_in_guild, &["{player} is online."]),
    (
        "guildof",
        in_a_guild,
        &[
            "{player} is in WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW as WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW, 125 members, joined 3472d 5h ago",
        ],
    ),
    (
        "commissions",
        commissions,
        &["{player} has done 123,456,789 mining commissions."],
    ),
    (
        "guild",
        a_named_guild,
        &[
            "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW [WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW] has 125 members, led by {player}, created 9 years ago.",
        ],
    ),
    (
        "garden",
        a_garden,
        &[
            "{player} (Pomegranate) Garden level 15 (1,000,008 with overflow), 123,456,789 visitors served, 1,234,567 unique visitors",
        ],
    ),
    (
        "bingo",
        a_bingo,
        &[
            "{player} has 123,400,000 Bingo points from 1,234 events, and 20 of 20 goals in the current one.",
        ],
    ),
    ("boop", boop, &["Booped {player}."]),
    (
        "8ball",
        |player| fun(player, "!8ball Will it fit?", &[(12, 7)]),
        &["{player}, you'll drop a Handle first."],
    ),
    (
        "coinflip",
        |player| fun(player, "!coinflip", &[(2, 0)]),
        &["{player} flipped heads."],
    ),
    (
        "dice",
        |player| roll(player, 1),
        &["{player} rolled a 1 on the High Class Archfiend Dice, -300 health."],
    ),
    (
        "dice",
        |player| roll(player, 6),
        &[
            "{player} rolled a 6 on the High Class Archfiend Dice and won 100M coins, after 12,345 rolls without one",
        ],
    ),
    (
        "dice",
        |player| roll(player, 7),
        &[
            "{player} rolled a 7 on the High Class Archfiend Dice and won their first Archfiend Dye after 1,234,568 rolls!",
        ],
    ),
    (
        "pick",
        |player| fun(player, "!pick Dungeons, Slayer", &[(2, 0)]),
        &["{player}, I pick Dungeons."],
    ),
    (
        "dicestats",
        |player| dice(player, "!dice stats"),
        &["{player} down 100B coins, 15,001 rolls, no sixes, no dyes, place 1 of 5"],
    ),
    (
        "dicetop",
        |player| dice(player, "!dice top"),
        &[
            "Top dice profit, #1 {player} down 100B, #2 {12} down 100.7B, #3 {11} down 101.3B, #4 {10} down 102B, #5 {9} down 102.7B, everyone down 506.7B",
        ],
    ),
    (
        "balance",
        |player| chips(player, "!balance", &[]),
        &["{player} has 127,456,789,012 chips."],
    ),
    (
        "daily",
        |player| chips(player, "!daily", &[]),
        &["{player} got 250 chips, and now has 127,456,789,262."],
    ),
    (
        "baltop",
        |player| chips(player, "!baltop", &[]),
        &[
            "Most chips of those who used them, #1 {player} ",
            " 127.5B, #2 {12} ",
            " 126.5B, #3 {11} ",
            " 125.5B, #4 {10} ",
            " 124.5B, #5 {9} ",
            " 123.5B",
        ],
    ),
    (
        "pay",
        |player| {
            let to = members_of(player)(12);
            chips(player, &format!("!pay {to} all"), &[])
        },
        &["{player} paid 127,456,789,012 chips to {12}, and now has 0."],
    ),
    (
        "bet",
        |player| chips(player, "!bet high all", &[(666, 0)]),
        &[
            "{player} hit the jackpot with a 7 on the High Class Archfiend Dice and won 6,245,382,661,588 chips, and now has 6,372,839,450,600.",
        ],
    ),
    (
        "slots",
        |player| chips(player, "!slots all", &[(6, 3), (6, 3), (6, 3)]),
        &[
            "{player} spun Redstone, Redstone, Redstone and won 2,421,678,991,228 chips, and now has 2,549,135,780,240.",
        ],
    ),
    (
        "link",
        linked,
        &[
            "{player} is now linked to wwwwwwwwwwwwwwwwwwwwwwwwwwwwww_9 on Discord. Not yours? Use !unlink.",
        ],
    ),
    (
        "unlink",
        unlinked,
        &["{player} is no longer linked to Discord."],
    ),
];
