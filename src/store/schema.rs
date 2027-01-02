// Each entry moves the schema one version up. An entry never changes, because a database that
// already ran it keeps its old schema (see docs/standards/database.md). SQLite's
// user_version holds the number of entries applied.
pub(super) const MIGRATIONS: &[&str] = &["
    PRAGMA application_id = 1213809234;
    CREATE TABLE microsoft_token (id INTEGER PRIMARY KEY CHECK (id = 1), token TEXT NOT NULL) STRICT;
    CREATE TABLE settings (key TEXT NOT NULL PRIMARY KEY, value TEXT NOT NULL) STRICT;
    CREATE TABLE history (
        id INTEGER PRIMARY KEY,
        at INTEGER NOT NULL,
        member INTEGER NOT NULL,
        setting TEXT NOT NULL,
        old TEXT,
        new TEXT
    ) STRICT;
    CREATE TABLE links (discord INTEGER PRIMARY KEY, uuid TEXT NOT NULL) STRICT;
    CREATE TABLE link_notices (discord INTEGER PRIMARY KEY, uuid TEXT NOT NULL) STRICT;
    CREATE TABLE link_refusals (
        uuid TEXT NOT NULL PRIMARY KEY,
        discord INTEGER NOT NULL,
        named TEXT,
        place INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE mutes (uuid TEXT NOT NULL PRIMARY KEY, until INTEGER NOT NULL, place INTEGER NOT NULL) STRICT;
    CREATE TABLE last_seen (uuid TEXT NOT NULL PRIMARY KEY, at INTEGER NOT NULL) STRICT;
    CREATE TABLE downtimes (since INTEGER NOT NULL PRIMARY KEY, until INTEGER, clean_stop INTEGER NOT NULL) STRICT;
    CREATE TABLE bans (
        uuid TEXT NOT NULL PRIMARY KEY,
        reason TEXT NOT NULL,
        officer INTEGER NOT NULL,
        at INTEGER NOT NULL,
        until INTEGER,
        left_to_officer INTEGER NOT NULL,
        place INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE waitlist (place INTEGER PRIMARY KEY, member INTEGER NOT NULL) STRICT;
    CREATE TABLE sign_up (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        channel INTEGER NOT NULL,
        message INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE offers (
        member INTEGER PRIMARY KEY,
        uuid TEXT NOT NULL,
        until INTEGER NOT NULL,
        dm_channel INTEGER,
        dm_message INTEGER
    ) STRICT;
    CREATE TABLE motd_schedule (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        lines TEXT NOT NULL,
        start_at INTEGER NOT NULL,
        end_at INTEGER,
        officer INTEGER NOT NULL,
        previous TEXT
    ) STRICT;
    CREATE TABLE inactivity (
        member INTEGER PRIMARY KEY,
        reason TEXT NOT NULL,
        until INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE limit_uses (
        officer INTEGER NOT NULL,
        action TEXT NOT NULL,
        at INTEGER NOT NULL,
        place INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE join_dates (uuid TEXT NOT NULL PRIMARY KEY, joined INTEGER NOT NULL, celebrated INTEGER) STRICT;
    CREATE TABLE departures (
        uuid TEXT NOT NULL,
        at INTEGER NOT NULL,
        kicked INTEGER NOT NULL,
        officer INTEGER,
        kicker TEXT,
        reason TEXT,
        place INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE approvals (
        channel INTEGER NOT NULL,
        message INTEGER NOT NULL,
        officer INTEGER NOT NULL,
        command TEXT NOT NULL,
        player_uuid TEXT,
        place INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE player_names (uuid TEXT NOT NULL PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL) STRICT;
    CREATE TABLE role_permissions (role INTEGER PRIMARY KEY, rank_ceiling TEXT, place INTEGER NOT NULL) STRICT;
    CREATE TABLE role_commands (
        role INTEGER NOT NULL,
        command TEXT NOT NULL,
        allowed INTEGER NOT NULL,
        place INTEGER NOT NULL,
        PRIMARY KEY (role, command)
    ) STRICT;
    CREATE TABLE given_join_roles (
        uuid TEXT NOT NULL,
        role INTEGER NOT NULL,
        place INTEGER NOT NULL,
        PRIMARY KEY (uuid, role)
    ) STRICT;
    CREATE TABLE waiting_role_removals (member INTEGER, role INTEGER NOT NULL, unlinked TEXT, place INTEGER NOT NULL) STRICT;
    CREATE TABLE rank_rules (
        rank TEXT NOT NULL PRIMARY KEY COLLATE NOCASE,
        experience INTEGER,
        days INTEGER,
        level INTEGER,
        place INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE rank_run (id INTEGER PRIMARY KEY CHECK (id = 1), at INTEGER NOT NULL) STRICT;
    CREATE TABLE invites (
        uuid TEXT NOT NULL PRIMARY KEY,
        officer INTEGER NOT NULL,
        rank TEXT,
        until INTEGER NOT NULL,
        place INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE skyblock_levels (uuid TEXT NOT NULL PRIMARY KEY, level INTEGER NOT NULL, at INTEGER NOT NULL) STRICT;
    CREATE TABLE guild_experience (
        uuid TEXT NOT NULL,
        day TEXT NOT NULL,
        experience INTEGER NOT NULL,
        PRIMARY KEY (uuid, day)
    ) STRICT;
    CREATE TABLE guild_data_read (id INTEGER PRIMARY KEY CHECK (id = 1), at INTEGER NOT NULL) STRICT;
    CREATE TABLE skyblock_version (id INTEGER PRIMARY KEY CHECK (id = 1), version TEXT NOT NULL) STRICT;
    CREATE TABLE been_in_guild (id INTEGER PRIMARY KEY CHECK (id = 1)) STRICT;
    CREATE TABLE bridge_server (id INTEGER PRIMARY KEY CHECK (id = 1), server INTEGER NOT NULL) STRICT;
    CREATE TABLE recommended_pressed (item TEXT NOT NULL PRIMARY KEY, place INTEGER NOT NULL) STRICT;
    CREATE TABLE mark_art (emoji INTEGER PRIMARY KEY, art TEXT NOT NULL) STRICT;
    CREATE TABLE head_art (emoji INTEGER PRIMARY KEY, art TEXT NOT NULL, checked INTEGER NOT NULL) STRICT;
", "
    CREATE TABLE announced_version (id INTEGER PRIMARY KEY CHECK (id = 1), version TEXT NOT NULL) STRICT;
", "
    CREATE TABLE left_server (id INTEGER PRIMARY KEY CHECK (id = 1), server INTEGER NOT NULL) STRICT;
", "
    CREATE TABLE rank_holds (uuid TEXT NOT NULL PRIMARY KEY) STRICT;
", "
    CREATE TABLE ban_cards (uuid TEXT NOT NULL PRIMARY KEY, channel INTEGER NOT NULL, message INTEGER NOT NULL) STRICT;
", "
    CREATE TABLE inactivity_graces (member INTEGER PRIMARY KEY, until INTEGER NOT NULL) STRICT;
", "
    CREATE TABLE dice_stats (
        uuid TEXT NOT NULL,
        dice TEXT NOT NULL,
        rolls INTEGER NOT NULL,
        sixes INTEGER NOT NULL,
        sevens INTEGER NOT NULL,
        dry INTEGER NOT NULL,
        longest_dry INTEGER NOT NULL,
        PRIMARY KEY (uuid, dice)
    ) STRICT;
", "
    ALTER TABLE rank_rules ADD COLUMN global_place INTEGER;
", "
    CREATE TABLE coleweight_round (id INTEGER PRIMARY KEY CHECK (id = 1), at INTEGER, costs TEXT) STRICT;
    CREATE TABLE coleweight_profiles (
        uuid TEXT NOT NULL,
        profile TEXT NOT NULL,
        weight REAL NOT NULL,
        at INTEGER NOT NULL,
        PRIMARY KEY (uuid, profile)
    ) STRICT;
    CREATE TABLE coleweight_places (uuid TEXT NOT NULL PRIMARY KEY, at INTEGER NOT NULL, place INTEGER) STRICT;
    CREATE TABLE gains (
        uuid TEXT NOT NULL,
        measure TEXT NOT NULL,
        at INTEGER NOT NULL,
        gain REAL NOT NULL,
        PRIMARY KEY (uuid, measure, at)
    ) STRICT;
", "
    CREATE TABLE ranks_adopted (id INTEGER PRIMARY KEY CHECK (id = 1)) STRICT;
    CREATE TABLE given_ranks (uuid TEXT NOT NULL PRIMARY KEY, rank TEXT NOT NULL) STRICT;
    CREATE TABLE grace_periods (
        uuid TEXT NOT NULL PRIMARY KEY,
        rank TEXT NOT NULL,
        global_place INTEGER NOT NULL,
        until INTEGER NOT NULL,
        met INTEGER
    ) STRICT;
    CREATE TABLE pending_demotions (
        uuid TEXT NOT NULL PRIMARY KEY,
        from_rank TEXT NOT NULL,
        to_rank TEXT NOT NULL,
        needed INTEGER NOT NULL,
        global_place INTEGER
    ) STRICT;
", "
    ALTER TABLE gains ADD COLUMN since INTEGER;
    CREATE TABLE competitions (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        measure TEXT NOT NULL,
        first INTEGER NOT NULL,
        last INTEGER NOT NULL,
        first_set INTEGER NOT NULL,
        stage TEXT NOT NULL,
        channel INTEGER,
        message INTEGER,
        post_due INTEGER NOT NULL,
        line_due INTEGER NOT NULL,
        unread INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE competition_sign_ups (
        competition INTEGER NOT NULL,
        uuid TEXT NOT NULL,
        PRIMARY KEY (competition, uuid)
    ) STRICT;
    CREATE TABLE competition_standings (
        competition INTEGER NOT NULL,
        uuid TEXT NOT NULL,
        gain REAL NOT NULL,
        PRIMARY KEY (competition, uuid)
    ) STRICT;
", "
    CREATE TABLE competition_removed_players (
        competition INTEGER NOT NULL,
        uuid TEXT NOT NULL,
        PRIMARY KEY (competition, uuid)
    ) STRICT;
", "
    ALTER TABLE competitions ADD COLUMN sign_up_until INTEGER;
", "
    ALTER TABLE dice_stats ADD COLUMN win_streak INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE dice_stats ADD COLUMN longest_win_streak INTEGER NOT NULL DEFAULT 0;
    UPDATE dice_stats SET win_streak = rolls > 0 AND dry = 0,
        longest_win_streak = sixes > 0 OR sevens > 0;
", "
    -- Without this, SQLite leaves the deleted rows readable in the file.
    PRAGMA secure_delete = ON;
    DROP TABLE guild_experience;
    DROP TABLE guild_data_read;
", "
    -- Without this, SQLite leaves the deleted rows readable in the file.
    PRAGMA secure_delete = ON;
    DELETE FROM settings WHERE key = 'discord.auto_link';
    DROP TABLE link_refusals;
", "
    CREATE TABLE guild_ranks (place INTEGER PRIMARY KEY, guild TEXT NOT NULL, rank TEXT NOT NULL) STRICT;
", "
    CREATE TABLE file_rewrite_due (id INTEGER) STRICT;
", "
    CREATE TABLE join_links (uuid TEXT NOT NULL PRIMARY KEY, username TEXT NOT NULL, until INTEGER NOT NULL) STRICT;
", "
    CREATE TABLE link_message (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        channel INTEGER NOT NULL,
        message INTEGER NOT NULL
    ) STRICT;
", "
    -- Without this, SQLite leaves the deleted rows readable in the file.
    PRAGMA secure_delete = ON;
    DELETE FROM settings WHERE key IN ('soopy.enabled', 'soopy.prefix');
    CREATE TABLE IF NOT EXISTS file_rewrite_due (id INTEGER) STRICT;
", "
    CREATE TABLE ban_accounts (uuid TEXT NOT NULL, discord INTEGER NOT NULL, PRIMARY KEY (uuid, discord)) STRICT;
    CREATE TABLE mute_accounts (uuid TEXT NOT NULL, discord INTEGER NOT NULL, PRIMARY KEY (uuid, discord)) STRICT;
    INSERT INTO ban_accounts (uuid, discord)
        SELECT bans.uuid, links.discord FROM bans JOIN links ON links.uuid = bans.uuid;
    INSERT INTO mute_accounts (uuid, discord)
        SELECT mutes.uuid, links.discord FROM mutes JOIN links ON links.uuid = mutes.uuid;
", "
    CREATE TABLE kept_guild (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        name TEXT NOT NULL,
        new_guild TEXT,
        confirmed INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE kept_guild_members (uuid TEXT NOT NULL PRIMARY KEY, rank TEXT) STRICT;
", "
    CREATE TABLE chips (
        uuid TEXT NOT NULL PRIMARY KEY,
        balance INTEGER NOT NULL,
        online_parts INTEGER NOT NULL,
        last_daily INTEGER,
        streak INTEGER NOT NULL
    ) STRICT;
", "
    CREATE TABLE first_listed (uuid TEXT NOT NULL PRIMARY KEY, at INTEGER NOT NULL) STRICT;
", "
    CREATE TABLE told_release (id INTEGER PRIMARY KEY CHECK (id = 1), version TEXT NOT NULL) STRICT;
", "
    CREATE TABLE last_patch_notes (id INTEGER PRIMARY KEY CHECK (id = 1), at INTEGER NOT NULL) STRICT;
"];
