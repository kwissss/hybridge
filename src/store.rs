use std::fs::{OpenOptions, Permissions};
use std::num::NonZeroU64;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, Params, ToSql};
use tracing::warn;

use crate::bridge::{self, Kept, Part, PlayerUuid, RowChanges};
use crate::telemetry;

mod announced_version;
mod approvals;
mod backups;
mod ban_cards;
mod bans;
mod been_in_guild;
mod bridge_server;
mod coleweight;
mod competitions;
mod departures;
mod dice_stats;
mod downtimes;
mod emoji_art;
mod guild_ranks;
mod inactivity;
mod join_dates;
mod last_seen;
mod left_server;
mod limits;
mod links;
mod microsoft_token;
mod migration;
mod motd;
mod permissions;
mod player_names;
mod rank_graces;
mod rank_holds;
mod rank_rules;
mod read;
mod read_error;
mod recommended_pressed;
mod settings;
mod skyblock_version;
mod waitlist;
mod worker;

pub use migration::OpenError;
use migration::{check, migrate};
pub use read_error::ReadError;
pub use worker::{StoreJob, spawn};

pub const DATABASE: &str = "/config/hybridge.db";

// Each entry moves the schema one version up. An entry never changes, because a database that
// already ran it keeps its old schema (see docs/standards/database.md). SQLite's
// user_version holds the number of entries applied.
const MIGRATIONS: &[&str] = &["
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
"];

#[derive(Clone)]
pub struct Store {
    connection: Arc<Mutex<Connection>>,
    backups: PathBuf,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        // The database holds a refresh token, so only the bridge user may read it. SQLite
        // gives its journal the same mode. The mode applies only to a new file, so a file
        // restored or copied in with a wider mode is narrowed.
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(path)
            .map_err(OpenError::File)?;
        let mode = file
            .metadata()
            .map_err(OpenError::File)?
            .permissions()
            .mode();
        // The mask covers setuid, setgid, the sticky bit, the owner's execute bit, and any
        // access of the group and others.
        if mode & 0o7177 != 0
            && let Err(err) = file.set_permissions(Permissions::from_mode(0o600))
        {
            warn!(error = %err, "cannot make the database readable by its owner only");
        }
        let mut connection = Connection::open(path)?;
        // A damaged file stops the start before a migration writes to it or copies it. A
        // migration runs in a transaction, so it leaves a sound file sound.
        check(&connection)?;
        migrate(&mut connection, path)?;

        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            backups: backups::folder(path),
        })
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    // Mutes, waitlist offers, and invites count their time left from now.
    pub fn kept(&self, now: SystemTime) -> Result<Kept, ReadError> {
        Ok(Kept {
            links: self.links()?,
            link_notices: self.link_notices()?,
            mutes: self.mutes(now)?,
            last_seen: self.last_seen()?,
            downtimes: self.downtimes()?,
            bans: self.bans()?,
            ban_cards: self.ban_cards()?,
            waitlist: self.waitlist(now)?,
            motd_schedule: self.motd_schedule()?,
            inactivity_notices: self.inactivity_notices()?,
            inactivity_graces: self.inactivity_graces()?,
            limit_uses: self.limit_uses()?,
            join_dates: self.join_dates()?,
            departures: self.departures()?,
            pending_approvals: self.pending_approvals()?,
            player_names: self.player_names()?,
            role_permissions: self.role_permissions()?,
            given_join_roles: self.given_join_roles()?,
            waiting_role_removals: self.waiting_role_removals()?,
            rank_rules: self.rank_rules()?,
            guild_ranks: self.guild_ranks()?,
            last_rank_run: self.last_rank_run()?,
            rank_holds: self.rank_holds()?,
            ranks_adopted: self.ranks_adopted()?,
            given_ranks: self.given_ranks()?,
            grace_periods: self.grace_periods()?,
            pending_demotions: self.pending_demotions()?,
            invites: self.invites(now)?,
            skyblock_version: self.skyblock_version()?,
            announced_version: self.announced_version()?,
            been_in_guild: self.been_in_guild()?,
            bridge_server: self.bridge_server()?,
            left_server: self.left_server()?,
            recommended_pressed: self.recommended_pressed()?,
            mark_art: self.mark_art()?,
            head_art: self.head_art()?,
            dice_stats: self.dice_stats()?,
            coleweight: self.coleweight()?,
            competitions: self.competitions()?,
            history: self.history(5)?,
        })
    }

    pub fn save(&self, part: &Part, now: SystemTime) -> rusqlite::Result<()> {
        match part {
            Part::Links(links) => self.save_links(links),
            Part::LinkNotices(notices) => self.save_link_notices(notices),
            Part::Mutes(mutes) => self.save_mutes(mutes, now),
            Part::LastSeen(changes) => self.save_last_seen(changes),
            Part::Downtimes(downtimes) => self.save_downtimes(downtimes),
            Part::Bans(bans) => self.save_bans(bans),
            Part::BanCards(cards) => self.save_ban_cards(cards),
            Part::Waitlist(waitlist) => self.save_waitlist(waitlist, now),
            Part::MotdSchedule(schedule) => self.save_motd_schedule(schedule.as_ref()),
            Part::InactivityNotices(notices) => self.save_inactivity_notices(notices),
            Part::InactivityGraces(graces) => self.save_inactivity_graces(graces),
            Part::LimitUses(uses) => self.save_limit_uses(uses),
            Part::JoinDates(dates) => self.save_join_dates(dates),
            Part::Departures(departures) => self.save_departures(departures),
            Part::PendingApprovals(pending) => self.save_pending_approvals(pending),
            Part::PlayerNames(changes) => self.save_player_names(changes),
            Part::RolePermissions(rows) => self.save_role_permissions(rows),
            Part::GivenJoinRoles(given) => self.save_given_join_roles(given),
            Part::WaitingRoleRemovals(waiting) => self.save_waiting_role_removals(waiting),
            Part::RankRules(rules) => self.save_rank_rules(rules),
            Part::GuildRanks(named) => self.save_guild_ranks(named),
            Part::LastRankRun(at) => self.save_last_rank_run(*at),
            Part::RankHolds(changes) => self.save_rank_holds(changes),
            Part::RanksAdopted(adopted) => self.save_ranks_adopted(*adopted),
            Part::GivenRanks(changes) => self.save_given_ranks(changes),
            Part::GracePeriods(changes) => self.save_grace_periods(changes),
            Part::PendingDemotions(changes) => self.save_pending_demotions(changes),
            Part::Invites(invites) => self.save_invites(invites, now),
            Part::SkyBlockVersion(version) => self.save_skyblock_version(version.as_deref()),
            Part::AnnouncedVersion(version) => self.save_announced_version(version.as_deref()),
            Part::BeenInGuild(been) => self.save_been_in_guild(*been),
            Part::BridgeServer(server) => self.save_bridge_server(*server),
            Part::LeftServer(server) => self.save_left_server(*server),
            Part::RecommendedPressed(items) => self.save_recommended_pressed(items),
            Part::MarkArt(marks) => self.save_mark_art(marks),
            Part::HeadArt(heads) => self.save_head_art(heads),
            Part::DiceStats(changes) => self.save_dice_stats(changes),
            Part::Coleweight(change) => self.save_coleweight(change, now),
            Part::Competitions(change) => self.save_competitions(change),
        }
    }

    // A failed write keeps the old state whole, because each write is one transaction.
    fn write(
        &self,
        what: &'static str,
        change: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<()>,
    ) -> rusqlite::Result<()> {
        let mut connection = self.connection();
        connection
            .transaction()
            .and_then(|transaction| {
                change(&transaction)?;
                transaction.commit()
            })
            .inspect_err(|err| {
                telemetry::warn_failed!(err, what, "cannot write to the database");
                telemetry::failed_write(what);
            })
    }

    // The table keys its rows by the player's UUID in its uuid column.
    fn save_rows<'a, T, P: Params>(
        &self,
        what: &'static str,
        table: &str,
        upsert: &str,
        changes: &'a RowChanges<T>,
        values: impl Fn(&'a T) -> P,
    ) -> rusqlite::Result<()> {
        self.write(what, |transaction| {
            let mut upsert = transaction.prepare(upsert)?;
            for row in &changes.written {
                upsert.execute(values(row))?;
            }
            let mut delete =
                transaction.prepare(&format!("DELETE FROM {table} WHERE uuid = ?1"))?;
            for uuid in &changes.removed {
                delete.execute([uuid])?;
            }
            Ok(())
        })
    }
}

// Discord IDs stay below 2^63, so they fit SQLite's signed integers.
fn sql_id(id: NonZeroU64) -> i64 {
    i64::try_from(id.get()).unwrap_or(i64::MAX)
}

fn discord_id(id: i64) -> Option<NonZeroU64> {
    NonZeroU64::new(u64::try_from(id).ok()?)
}

// A row whose UUID is not in the form that the store writes is left out.
fn player_uuid(text: String) -> Option<PlayerUuid> {
    PlayerUuid::parse(&text)
}

impl ToSql for PlayerUuid {
    fn to_sql(&self, assign: rusqlite::types::Assign) -> rusqlite::Result<()> {
        self.as_str().to_sql(assign)
    }
}

fn unix(time: SystemTime) -> i64 {
    i64::try_from(bridge::unix(time)).unwrap_or(i64::MAX)
}

fn time(seconds: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u64::try_from(seconds).unwrap_or_default())
}

#[cfg(test)]
mod backup_tests;
#[cfg(test)]
mod coleweight_tests;
#[cfg(test)]
mod competition_tests;
#[cfg(test)]
mod database_tests;
#[cfg(test)]
mod deleting_migration_tests;
#[cfg(test)]
mod dice_stats_tests;
#[cfg(test)]
mod guild_rank_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod migration_tests;
#[cfg(test)]
mod order_tests;
#[cfg(test)]
mod player_tests;
#[cfg(test)]
mod schema_tests;
#[cfg(test)]
mod tests;
