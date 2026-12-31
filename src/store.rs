use std::fs::{OpenOptions, Permissions};
use std::num::NonZeroU64;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, Params, ToSql};
use tracing::warn;

use crate::bridge::{self, Kept, MessageRef, Part, PlayerUuid, RowChanges};
use crate::telemetry;

mod announced_version;
mod approvals;
mod backups;
mod ban_cards;
mod bans;
mod been_in_guild;
mod bridge_server;
mod chips;
mod coleweight;
mod competitions;
mod departures;
mod dice_stats;
mod downtimes;
mod emoji_art;
mod guild_ranks;
mod inactivity;
mod join_dates;
mod join_links;
mod kept_guild;
mod last_seen;
mod left_server;
mod limits;
mod link_message;
mod linked_accounts;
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
mod schema;
mod settings;
mod skyblock_version;
mod told_release;
mod waitlist;
mod worker;

pub use migration::OpenError;
use migration::{check, migrate};
pub use read_error::ReadError;
use schema::MIGRATIONS;
pub use worker::{StoreJob, spawn};

pub const DATABASE: &str = "/config/hybridge.db";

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
            link_message: self.link_message()?,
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
            join_links: self.join_links()?,
            departures: self.departures()?,
            pending_approvals: self.pending_approvals()?,
            player_names: self.player_names()?,
            role_permissions: self.role_permissions()?,
            given_join_roles: self.given_join_roles()?,
            waiting_role_removals: self.waiting_role_removals()?,
            rank_rules: self.rank_rules()?,
            guild_ranks: self.guild_ranks()?,
            kept_guild: self.kept_guild()?,
            last_rank_run: self.last_rank_run()?,
            rank_holds: self.rank_holds()?,
            ranks_adopted: self.ranks_adopted()?,
            given_ranks: self.given_ranks()?,
            grace_periods: self.grace_periods()?,
            pending_demotions: self.pending_demotions()?,
            invites: self.invites(now)?,
            skyblock_version: self.skyblock_version()?,
            announced_version: self.announced_version()?,
            told_release: self.told_release()?,
            been_in_guild: self.been_in_guild()?,
            bridge_server: self.bridge_server()?,
            left_server: self.left_server()?,
            recommended_pressed: self.recommended_pressed()?,
            mark_art: self.mark_art()?,
            head_art: self.head_art()?,
            dice_stats: self.dice_stats()?,
            chips: self.chips()?,
            coleweight: self.coleweight()?,
            competitions: self.competitions()?,
            history: self.history(5)?,
        })
    }

    pub fn save(&self, part: &Part, now: SystemTime) -> rusqlite::Result<()> {
        match part {
            Part::Links(links) => self.save_links(links),
            Part::LinkNotices(notices) => self.save_link_notices(notices),
            Part::LinkMessage(posted) => self.save_link_message(*posted),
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
            Part::JoinLinks(links) => self.save_join_links(links),
            Part::Departures(departures) => self.save_departures(departures),
            Part::PendingApprovals(pending) => self.save_pending_approvals(pending),
            Part::PlayerNames(changes) => self.save_player_names(changes),
            Part::RolePermissions(rows) => self.save_role_permissions(rows),
            Part::GivenJoinRoles(given) => self.save_given_join_roles(given),
            Part::WaitingRoleRemovals(waiting) => self.save_waiting_role_removals(waiting),
            Part::RankRules(rules) => self.save_rank_rules(rules),
            Part::GuildRanks(named) => self.save_guild_ranks(named),
            Part::KeptGuild(guild) => self.save_kept_guild(guild.as_ref()),
            Part::LastRankRun(at) => self.save_last_rank_run(*at),
            Part::RankHolds(changes) => self.save_rank_holds(changes),
            Part::RanksAdopted(adopted) => self.save_ranks_adopted(*adopted),
            Part::GivenRanks(changes) => self.save_given_ranks(changes),
            Part::GracePeriods(changes) => self.save_grace_periods(changes),
            Part::PendingDemotions(changes) => self.save_pending_demotions(changes),
            Part::Invites(invites) => self.save_invites(invites, now),
            Part::SkyBlockVersion(version) => self.save_skyblock_version(version.as_deref()),
            Part::AnnouncedVersion(version) => self.save_announced_version(version.as_deref()),
            Part::ToldRelease(version) => self.save_told_release(version.as_deref()),
            Part::BeenInGuild(been) => self.save_been_in_guild(*been),
            Part::BridgeServer(server) => self.save_bridge_server(*server),
            Part::LeftServer(server) => self.save_left_server(*server),
            Part::RecommendedPressed(items) => self.save_recommended_pressed(items),
            Part::MarkArt(marks) => self.save_mark_art(marks),
            Part::HeadArt(heads) => self.save_head_art(heads),
            Part::DiceStats(changes) => self.save_dice_stats(changes),
            Part::Chips(changes) => self.save_chips(changes),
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

fn message(channel: Option<i64>, message: Option<i64>) -> Option<MessageRef> {
    Some(MessageRef {
        channel: discord_id(channel?)?,
        message: discord_id(message?)?,
    })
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
mod chips_tests;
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
mod eight_ball_answer_tests;
#[cfg(test)]
mod failed_migration_tests;
#[cfg(test)]
mod guild_rank_tests;
#[cfg(test)]
mod join_link_tests;
#[cfg(test)]
mod kept_guild_tests;
#[cfg(test)]
mod link_message_tests;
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
#[cfg(test)]
mod told_release_tests;
