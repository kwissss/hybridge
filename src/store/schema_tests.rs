use super::tests::{Folder, member, save};
use super::*;
use crate::bridge::tests::STEVE;
use crate::bridge::{
    ColeweightChange, ColeweightGain, Competition, CompetitionChange, DailyLimit, Dice, DiceCount,
    KEYS, LimitUse, Recommended, RolePermissions, SettingValue, Stage, all_commands,
};

// The schema of a fresh database. A database keeps the schema that it was made with, so after a
// release a changed entry of MIGRATIONS would leave the older databases on another schema at the
// same version. A change then comes as a new entry, and this snapshot changes with it.
const SCHEMA: [&str; 62] = [
    "CREATE TABLE announced_version (id INTEGER PRIMARY KEY CHECK (id = 1), version TEXT NOT NULL) STRICT",
    "CREATE TABLE approvals ( channel INTEGER NOT NULL, message INTEGER NOT NULL, officer INTEGER NOT NULL, command TEXT NOT NULL, player_uuid TEXT, place INTEGER NOT NULL ) STRICT",
    "CREATE TABLE ban_accounts (uuid TEXT NOT NULL, discord INTEGER NOT NULL, PRIMARY KEY (uuid, discord)) STRICT",
    "CREATE TABLE ban_cards (uuid TEXT NOT NULL PRIMARY KEY, channel INTEGER NOT NULL, message INTEGER NOT NULL) STRICT",
    "CREATE TABLE bans ( uuid TEXT NOT NULL PRIMARY KEY, reason TEXT NOT NULL, officer INTEGER NOT NULL, at INTEGER NOT NULL, until INTEGER, left_to_officer INTEGER NOT NULL, place INTEGER NOT NULL ) STRICT",
    "CREATE TABLE been_in_guild (id INTEGER PRIMARY KEY CHECK (id = 1)) STRICT",
    "CREATE TABLE bridge_server (id INTEGER PRIMARY KEY CHECK (id = 1), server INTEGER NOT NULL) STRICT",
    "CREATE TABLE chips ( uuid TEXT NOT NULL PRIMARY KEY, balance INTEGER NOT NULL, online_parts INTEGER NOT NULL, last_daily INTEGER, streak INTEGER NOT NULL ) STRICT",
    "CREATE TABLE coleweight_places (uuid TEXT NOT NULL PRIMARY KEY, at INTEGER NOT NULL, place INTEGER) STRICT",
    "CREATE TABLE coleweight_profiles ( uuid TEXT NOT NULL, profile TEXT NOT NULL, weight REAL NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (uuid, profile) ) STRICT",
    "CREATE TABLE coleweight_round (id INTEGER PRIMARY KEY CHECK (id = 1), at INTEGER, costs TEXT) STRICT",
    "CREATE TABLE competition_removed_players ( competition INTEGER NOT NULL, uuid TEXT NOT NULL, PRIMARY KEY (competition, uuid) ) STRICT",
    "CREATE TABLE competition_sign_ups ( competition INTEGER NOT NULL, uuid TEXT NOT NULL, PRIMARY KEY (competition, uuid) ) STRICT",
    "CREATE TABLE competition_standings ( competition INTEGER NOT NULL, uuid TEXT NOT NULL, gain REAL NOT NULL, PRIMARY KEY (competition, uuid) ) STRICT",
    "CREATE TABLE competitions ( id INTEGER PRIMARY KEY, name TEXT NOT NULL, measure TEXT NOT NULL, first INTEGER NOT NULL, last INTEGER NOT NULL, first_set INTEGER NOT NULL, stage TEXT NOT NULL, channel INTEGER, message INTEGER, post_due INTEGER NOT NULL, line_due INTEGER NOT NULL, unread INTEGER NOT NULL , sign_up_until INTEGER) STRICT",
    "CREATE TABLE departures ( uuid TEXT NOT NULL, at INTEGER NOT NULL, kicked INTEGER NOT NULL, officer INTEGER, kicker TEXT, reason TEXT, place INTEGER NOT NULL ) STRICT",
    "CREATE TABLE dice_stats ( uuid TEXT NOT NULL, dice TEXT NOT NULL, rolls INTEGER NOT NULL, sixes INTEGER NOT NULL, sevens INTEGER NOT NULL, dry INTEGER NOT NULL, longest_dry INTEGER NOT NULL, win_streak INTEGER NOT NULL DEFAULT 0, longest_win_streak INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (uuid, dice) ) STRICT",
    "CREATE TABLE downtimes (since INTEGER NOT NULL PRIMARY KEY, until INTEGER, clean_stop INTEGER NOT NULL) STRICT",
    "CREATE TABLE first_listed (uuid TEXT NOT NULL PRIMARY KEY, at INTEGER NOT NULL) STRICT",
    "CREATE TABLE gains ( uuid TEXT NOT NULL, measure TEXT NOT NULL, at INTEGER NOT NULL, gain REAL NOT NULL, since INTEGER, PRIMARY KEY (uuid, measure, at) ) STRICT",
    "CREATE TABLE given_join_roles ( uuid TEXT NOT NULL, role INTEGER NOT NULL, place INTEGER NOT NULL, PRIMARY KEY (uuid, role) ) STRICT",
    "CREATE TABLE given_ranks (uuid TEXT NOT NULL PRIMARY KEY, rank TEXT NOT NULL) STRICT",
    "CREATE TABLE grace_periods ( uuid TEXT NOT NULL PRIMARY KEY, rank TEXT NOT NULL, global_place INTEGER NOT NULL, until INTEGER NOT NULL, met INTEGER ) STRICT",
    "CREATE TABLE guild_ranks (place INTEGER PRIMARY KEY, guild TEXT NOT NULL, rank TEXT NOT NULL) STRICT",
    "CREATE TABLE head_art (emoji INTEGER PRIMARY KEY, art TEXT NOT NULL, checked INTEGER NOT NULL) STRICT",
    "CREATE TABLE history ( id INTEGER PRIMARY KEY, at INTEGER NOT NULL, member INTEGER NOT NULL, setting TEXT NOT NULL, old TEXT, new TEXT ) STRICT",
    "CREATE TABLE inactivity ( member INTEGER PRIMARY KEY, reason TEXT NOT NULL, until INTEGER NOT NULL ) STRICT",
    "CREATE TABLE inactivity_graces (member INTEGER PRIMARY KEY, until INTEGER NOT NULL) STRICT",
    "CREATE TABLE invites ( uuid TEXT NOT NULL PRIMARY KEY, officer INTEGER NOT NULL, rank TEXT, until INTEGER NOT NULL, place INTEGER NOT NULL ) STRICT",
    "CREATE TABLE join_dates (uuid TEXT NOT NULL PRIMARY KEY, joined INTEGER NOT NULL, celebrated INTEGER) STRICT",
    "CREATE TABLE join_links (uuid TEXT NOT NULL PRIMARY KEY, username TEXT NOT NULL, until INTEGER NOT NULL) STRICT",
    "CREATE TABLE kept_guild ( id INTEGER PRIMARY KEY CHECK (id = 1), name TEXT NOT NULL, new_guild TEXT, confirmed INTEGER NOT NULL ) STRICT",
    "CREATE TABLE kept_guild_members (uuid TEXT NOT NULL PRIMARY KEY, rank TEXT) STRICT",
    "CREATE TABLE last_patch_notes (id INTEGER PRIMARY KEY CHECK (id = 1), at INTEGER NOT NULL) STRICT",
    "CREATE TABLE last_seen (uuid TEXT NOT NULL PRIMARY KEY, at INTEGER NOT NULL) STRICT",
    "CREATE TABLE left_server (id INTEGER PRIMARY KEY CHECK (id = 1), server INTEGER NOT NULL) STRICT",
    "CREATE TABLE limit_uses ( officer INTEGER NOT NULL, action TEXT NOT NULL, at INTEGER NOT NULL, place INTEGER NOT NULL ) STRICT",
    "CREATE TABLE link_message ( id INTEGER PRIMARY KEY CHECK (id = 1), channel INTEGER NOT NULL, message INTEGER NOT NULL ) STRICT",
    "CREATE TABLE link_notices (discord INTEGER PRIMARY KEY, uuid TEXT NOT NULL) STRICT",
    "CREATE TABLE links (discord INTEGER PRIMARY KEY, uuid TEXT NOT NULL) STRICT",
    "CREATE TABLE mark_art (emoji INTEGER PRIMARY KEY, art TEXT NOT NULL) STRICT",
    "CREATE TABLE microsoft_token (id INTEGER PRIMARY KEY CHECK (id = 1), token TEXT NOT NULL) STRICT",
    "CREATE TABLE motd_schedule ( id INTEGER PRIMARY KEY CHECK (id = 1), lines TEXT NOT NULL, start_at INTEGER NOT NULL, end_at INTEGER, officer INTEGER NOT NULL, previous TEXT ) STRICT",
    "CREATE TABLE mute_accounts (uuid TEXT NOT NULL, discord INTEGER NOT NULL, PRIMARY KEY (uuid, discord)) STRICT",
    "CREATE TABLE mutes (uuid TEXT NOT NULL PRIMARY KEY, until INTEGER NOT NULL, place INTEGER NOT NULL) STRICT",
    "CREATE TABLE offers ( member INTEGER PRIMARY KEY, uuid TEXT NOT NULL, until INTEGER NOT NULL, dm_channel INTEGER, dm_message INTEGER ) STRICT",
    "CREATE TABLE pending_demotions ( uuid TEXT NOT NULL PRIMARY KEY, from_rank TEXT NOT NULL, to_rank TEXT NOT NULL, needed INTEGER NOT NULL, global_place INTEGER ) STRICT",
    "CREATE TABLE player_names (uuid TEXT NOT NULL PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL) STRICT",
    "CREATE TABLE rank_holds (uuid TEXT NOT NULL PRIMARY KEY) STRICT",
    "CREATE TABLE rank_rules ( rank TEXT NOT NULL PRIMARY KEY COLLATE NOCASE, experience INTEGER, days INTEGER, level INTEGER, place INTEGER NOT NULL , global_place INTEGER) STRICT",
    "CREATE TABLE rank_run (id INTEGER PRIMARY KEY CHECK (id = 1), at INTEGER NOT NULL) STRICT",
    "CREATE TABLE ranks_adopted (id INTEGER PRIMARY KEY CHECK (id = 1)) STRICT",
    "CREATE TABLE recommended_pressed (item TEXT NOT NULL PRIMARY KEY, place INTEGER NOT NULL) STRICT",
    "CREATE TABLE role_commands ( role INTEGER NOT NULL, command TEXT NOT NULL, allowed INTEGER NOT NULL, place INTEGER NOT NULL, PRIMARY KEY (role, command) ) STRICT",
    "CREATE TABLE role_permissions (role INTEGER PRIMARY KEY, rank_ceiling TEXT, place INTEGER NOT NULL) STRICT",
    "CREATE TABLE settings (key TEXT NOT NULL PRIMARY KEY, value TEXT NOT NULL) STRICT",
    "CREATE TABLE sign_up ( id INTEGER PRIMARY KEY CHECK (id = 1), channel INTEGER NOT NULL, message INTEGER NOT NULL ) STRICT",
    "CREATE TABLE skyblock_levels (uuid TEXT NOT NULL PRIMARY KEY, level INTEGER NOT NULL, at INTEGER NOT NULL) STRICT",
    "CREATE TABLE skyblock_version (id INTEGER PRIMARY KEY CHECK (id = 1), version TEXT NOT NULL) STRICT",
    "CREATE TABLE told_release (id INTEGER PRIMARY KEY CHECK (id = 1), version TEXT NOT NULL) STRICT",
    "CREATE TABLE waiting_role_removals (member INTEGER, role INTEGER NOT NULL, unlinked TEXT, place INTEGER NOT NULL) STRICT",
    "CREATE TABLE waitlist (place INTEGER PRIMARY KEY, member INTEGER NOT NULL) STRICT",
];

#[test]
fn the_starting_schema_stays_as_released() {
    let folder = Folder::new("schema");
    drop(Store::open(&folder.database()).unwrap());
    let connection = Connection::open(folder.database()).unwrap();
    let mut statement = connection
        .prepare("SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL ORDER BY name")
        .unwrap();
    let schema: Vec<String> = statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|sql| {
            sql.unwrap()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    assert_eq!(schema, SCHEMA);
}

fn texts(folder: &Folder, sql: &str) -> Vec<String> {
    let connection = Connection::open(folder.database()).unwrap();
    let mut statement = connection.prepare(sql).unwrap();
    statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

// A stored word that the bridge no longer knows drops its row at the start, and the next save
// deletes it. A new word joins these lists, and an old word stays as it is.
#[test]
fn the_stored_words_stay_as_released() {
    let folder = Folder::new("words");
    let store = Store::open(&folder.database()).unwrap();
    let used = |limit| LimitUse {
        officer: member(1),
        limit,
        at: UNIX_EPOCH,
    };
    let limits = [DailyLimit::Kick, DailyLimit::Mute, DailyLimit::Ban];
    save(&store, Part::LimitUses(limits.map(used).to_vec()));
    assert_eq!(
        texts(&folder, "SELECT action FROM limit_uses ORDER BY action"),
        ["ban", "kick", "mute"]
    );
    let officers = RolePermissions {
        role: member(8),
        commands: Vec::new(),
        turned_off: Vec::new(),
        rank_ceiling: Some("Senior Member".into()),
    };
    save(&store, Part::RolePermissions(vec![officers]));
    assert_eq!(
        texts(&folder, "SELECT rank_ceiling FROM role_permissions"),
        ["Senior Member"]
    );
    let items = vec![
        Recommended::LogChannel,
        Recommended::OfficerChannel,
        Recommended::OfficerRoles,
        Recommended::AdminRoles,
        Recommended::ApiKey,
    ];
    save(&store, Part::RecommendedPressed(items));
    assert_eq!(
        texts(
            &folder,
            "SELECT item FROM recommended_pressed ORDER BY place"
        ),
        [
            "log_channel",
            "officer_channel",
            "officer_roles",
            "admin_roles",
            "api_key"
        ]
    );
    let rolled = |dice| DiceCount {
        uuid: STEVE,
        dice,
        rolls: 1,
        sixes: 0,
        sevens: 0,
        dry: 1,
        longest_dry: 1,
        win_streak: 0,
        longest_win_streak: 0,
    };
    let changes = RowChanges {
        written: Dice::ALL.map(rolled).to_vec(),
        removed: vec![],
    };
    save(&store, Part::DiceStats(changes));
    assert_eq!(
        texts(&folder, "SELECT dice FROM dice_stats ORDER BY dice"),
        ["high", "normal"]
    );
    let gain = ColeweightGain {
        uuid: STEVE,
        at: SystemTime::now(),
        since: None,
        gain: 1.5,
    };
    save(
        &store,
        Part::Coleweight(ColeweightChange::Counted {
            costs: None,
            profiles: vec![],
            gains: vec![gain],
        }),
    );
    assert_eq!(texts(&folder, "SELECT measure FROM gains"), ["coleweight"]);
    let competition = |(id, stage)| Competition {
        id,
        name: "Winter Rush".into(),
        first: UNIX_EPOCH,
        last: UNIX_EPOCH,
        sign_up_until: None,
        first_set: UNIX_EPOCH,
        stage,
        sign_ups: [].into(),
        removed_players: [].into(),
        card: None,
        post_due: false,
        line_due: None,
        standings: vec![],
        unread: 0,
    };
    for written in (1..).zip(Stage::ALL).map(competition) {
        let part = Part::Competitions(CompetitionChange::Written(written));
        save(&store, part);
    }
    assert_eq!(
        texts(
            &folder,
            "SELECT stage || ' ' || measure FROM competitions ORDER BY id"
        ),
        [
            "planned coleweight",
            "running coleweight",
            "ended coleweight"
        ]
    );
    let commands: Vec<&str> = all_commands().map(|command| command.name).collect();
    assert_eq!(
        commands,
        [
            "level",
            "sb",
            "profiles",
            "skills",
            "catacombs",
            "slayer",
            "bestiary",
            "floor",
            "pb",
            "kuudra",
            "lastrun",
            "trophyfish",
            "essence",
            "purse",
            "networth",
            "museum",
            "collection",
            "sack",
            "deaths",
            "kills",
            "damage",
            "ap",
            "diana",
            "dragons",
            "gifts",
            "chocolate",
            "pet",
            "dojo",
            "faction",
            "rift",
            "fishing",
            "minions",
            "garden",
            "jacob",
            "safari",
            "shards",
            "traps",
            "powder",
            "hotm",
            "nucleus",
            "scatha",
            "corpses",
            "commissions",
            "ores",
            "fossils",
            "hotf",
            "trees",
            "forge",
            "fetchur",
            "fairysouls",
            "coleweight",
            "coleweighttop",
            "competition",
            "online",
            "seen",
            "guildof",
            "guild",
            "list",
            "gexp",
            "nextrank",
            "requirements",
            "mayor",
            "nextmayor",
            "events",
            "bingo",
            "firesale",
            "weather",
            "boop",
            "boo",
            "8ball",
            "coinflip",
            "dice",
            "pick",
            "dicestats",
            "dicetop",
            "calc",
            "balance",
            "daily",
            "baltop",
            "pay",
            "bet",
            "slots",
            "status",
            "help",
            "reconnect",
            "logout",
            "mute",
            "unmute",
            "invite",
            "kick",
            "promote",
            "demote",
            "setrank",
            "accept",
            "leave",
            "join",
            "slow",
            "guildinfo",
            "quest",
            "top",
            "member",
            "history",
            "log",
            "link",
            "unlink",
            "forcelink",
            "inactivity",
            "back",
            "ban",
            "unban",
            "bz",
            "ah",
        ]
    );
    let keys: Vec<&str> = KEYS.iter().map(|key| key.name()).collect();
    assert_eq!(
        keys,
        [
            "discord.guild_channel",
            "discord.officer_channel",
            "discord.log_channel",
            "discord.alert_role",
            "discord.officer_roles",
            "discord.admin_roles",
            "discord.verified_role",
            "discord.link_channel",
            "discord.guild_member_roles",
            "discord.join_roles",
            "discord.rank_roles",
            "discord.sync_nicknames",
            "discord.nickname_exempt_roles",
            "discord.auto_link",
            "commands.prefix",
            "commands.in_game",
            "commands.fun",
            "commands.8ball_answers",
            "commands.auction_prices",
            "commands.networth",
            "coleweight.enabled",
            "coleweight.leaderboards",
            "chips.enabled",
            "chips.per_hour",
            "chips.daily",
            "relay.filtered_words",
            "relay.chat_look",
            "relay.card_head",
            "relay.player_post",
            "relay.chat_time",
            "relay.hypixel_rank",
            "relay.guild_rank",
            "relay.chat_color",
            "relay.link_encoder",
            "relay.reactions",
            "relay.minecraft_names",
            "relay.only_linked",
            "guild_notifications.logins",
            "joining.auto_accept",
            "joining.min_level",
            "joining.max_coleweight_place",
            "joining.welcome",
            "joining.welcome_template",
            "joining.waitlist_channel",
            "inactivity.max_duration",
            "limits.kicks",
            "limits.mutes",
            "limits.bans",
            "approval.kick",
            "approval.ban",
            "approval.demote",
            "purge.last_seen_days",
            "purge.min_experience",
            "purge.new_member_days",
            "purge.protected_ranks",
            "auto_ranks.enabled",
            "auto_ranks.demote_lost_place",
            "hypixel_news.status",
            "hypixel_news.skyblock_updates",
            "hypixel_news.patch_notes",
            "hypixel_news.new_mayor",
            "hypixel_news.election_opens",
            "hypixel_news.fishing_festival",
            "hypixel_news.spooky_festival",
            "hypixel_news.season_of_jerry",
        ]
    );
    let choices: Vec<(&str, &str)> = KEYS
        .iter()
        .filter(|key| matches!(key.default_value(), SettingValue::Pick(..)))
        .map(|key| (key.name(), key.kind().expected()))
        .collect();
    assert_eq!(
        choices,
        [
            ("relay.chat_look", "card or player"),
            ("relay.card_head", "off, small, or large"),
            ("relay.player_post", "text or card"),
            ("relay.chat_color", "rank, plus, guild_rank, or none"),
            ("relay.link_encoder", "pridge or none"),
            ("guild_notifications.logins", "on, grouped, or off"),
        ]
    );
}
