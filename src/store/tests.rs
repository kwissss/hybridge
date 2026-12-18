use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::*;
use crate::bridge::{
    Ban, DailyLimit, Departure, InactivityNotice, JoinDate, Kick, LimitUse, MessageRef,
    MotdSchedule, Offer, PendingApproval, PlayerName, RankRule, RolePermissions, WaitlistState,
};

// Each test gets its own folder, so the tests can run at the same time.
pub(super) struct Folder(PathBuf);

impl Folder {
    pub(super) fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("hybridge-store-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    pub(super) fn database(&self) -> PathBuf {
        self.0.join("hybridge.db")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) const fn uuid(text: &str) -> PlayerUuid {
    PlayerUuid::parse(text).unwrap()
}

pub(super) fn member(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

// Only mutes and offers count their time from the clock, and their tests pass it.
pub(super) fn kept(store: &Store) -> Kept {
    store.kept(UNIX_EPOCH)
}

pub(super) fn save(store: &Store, part: Part) {
    store.save(&part, UNIX_EPOCH).unwrap();
}

#[test]
fn bans_survive_a_restart() {
    let folder = Folder::new("bans");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).bans, []);
    let ban = |uuid: PlayerUuid, until: Option<u64>| Ban {
        uuid,
        reason: "griefing".into(),
        officer: member(1_234_567_890_123_456_789),
        at: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        until: until.map(|seconds| UNIX_EPOCH + Duration::from_secs(seconds)),
    };
    let steve = ban(uuid("8667ba71b85a4004af54457a9734eed7"), None);
    let alex = ban(
        uuid("ec561538f3fd461daff5086b22154bce"),
        Some(1_702_592_000),
    );
    save(&store, Part::Bans(vec![steve.clone()]));
    save(&store, Part::Bans(vec![steve.clone(), alex.clone()]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).bans, [steve, alex]);
}

#[test]
fn inactivity_notices_survive_a_restart() {
    let folder = Folder::new("inactivity");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).inactivity_notices, []);
    let notice = |id: u64, reason: &str, until: u64| InactivityNotice {
        member: member(id),
        reason: reason.into(),
        until: UNIX_EPOCH + Duration::from_secs(until),
    };
    let steve = notice(1_234_567_890_123_456_789, "vacation", 1_702_592_000);
    let alex = notice(8, "", 1_702_600_000);
    save(&store, Part::InactivityNotices(vec![steve.clone()]));
    save(
        &store,
        Part::InactivityNotices(vec![steve.clone(), alex.clone()]),
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).inactivity_notices, [steve, alex]);
}

#[test]
fn limit_uses_survive_a_restart() {
    let folder = Folder::new("limit-uses");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).limit_uses, []);
    let used = |limit: DailyLimit, seconds: u64| LimitUse {
        officer: member(1_234_567_890_123_456_789),
        limit,
        at: UNIX_EPOCH + Duration::from_secs(seconds),
    };
    let kick = used(DailyLimit::Kick, 1_700_000_000);
    let mute = used(DailyLimit::Mute, 1_700_000_100);
    let ban = used(DailyLimit::Ban, 1_700_000_200);
    save(&store, Part::LimitUses(vec![kick.clone()]));
    save(
        &store,
        Part::LimitUses(vec![mute.clone(), ban.clone(), kick.clone()]),
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).limit_uses, [mute, ban, kick]);
}

#[test]
fn role_permissions_survive_a_restart() {
    let folder = Folder::new("role-permissions");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).role_permissions, []);
    let helpers = RolePermissions {
        role: member(1_234_567_890_123_456_789),
        commands: vec!["invite".into(), "kick".into()],
        rank_ceiling: Some("Senior Member".into()),
    };
    let sister_officers = RolePermissions {
        role: member(8),
        commands: Vec::new(),
        rank_ceiling: Some("Officer".into()),
    };
    let trial = RolePermissions {
        role: member(9),
        commands: vec!["mute".into()],
        rank_ceiling: None,
    };
    save(&store, Part::RolePermissions(vec![helpers.clone()]));
    save(
        &store,
        Part::RolePermissions(vec![
            helpers.clone(),
            sister_officers.clone(),
            trial.clone(),
        ]),
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).role_permissions,
        [helpers, sister_officers, trial]
    );
}

#[test]
fn pending_approval_requests_survive_a_restart() {
    let folder = Folder::new("approvals");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).pending_approvals, []);
    let pending = |message: u64, command: &str, player_uuid| PendingApproval {
        post: MessageRef {
            channel: member(1_234_567_890_123_456_789),
            message: member(message),
        },
        officer: member(7),
        command: command.into(),
        player_uuid,
    };
    let kick = pending(
        1,
        "/kick Steve spam",
        Some(uuid("0123456789abcdef0123456789abcdef")),
    );
    // The player directory did not know the name at the request.
    let ban = pending(2, "/ban Alex griefing 7d", None);
    save(&store, Part::PendingApprovals(vec![kick.clone()]));
    save(
        &store,
        Part::PendingApprovals(vec![ban.clone(), kick.clone()]),
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).pending_approvals, [ban, kick]);
    save(&store, Part::PendingApprovals(Vec::new()));
    assert_eq!(kept(&store).pending_approvals, []);
}

#[test]
fn the_microsoft_token_is_replaced_and_kept() {
    let folder = Folder::new("token");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token(), None);
    store.save_microsoft_token("first");
    store.save_microsoft_token("second");
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().as_deref(), Some("second"));
}

#[test]
fn a_setting_change_keeps_the_value_and_a_history_row() {
    let folder = Folder::new("settings");
    let store = Store::open(&folder.database()).unwrap();
    let at = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let set = Change {
        at,
        member: member(42),
        setting: "discord.officer_channel".into(),
        old: None,
        new: Some("55".into()),
    };
    let reset = Change {
        at: at + Duration::from_secs(60),
        old: Some("55".into()),
        new: None,
        ..set.clone()
    };
    let prefix = Change {
        setting: "commands.prefix".into(),
        new: Some("?".into()),
        ..set.clone()
    };
    store.change_setting(&set).unwrap();
    store.change_setting(&prefix).unwrap();
    assert_eq!(
        store.settings(),
        [
            ("commands.prefix".to_string(), "?".to_string()),
            ("discord.officer_channel".to_string(), "55".to_string()),
        ]
    );
    store.change_setting(&reset).unwrap();
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        store.settings(),
        [("commands.prefix".to_string(), "?".to_string())]
    );
    assert_eq!(kept(&store).history, [reset, prefix, set]);
}

#[test]
fn a_refreshed_token_replaces_only_the_token_it_came_from() {
    let folder = Folder::new("token-refresh");
    let store = Store::open(&folder.database()).unwrap();
    store.save_microsoft_token("old");
    store.replace_microsoft_token("old", "refreshed");
    assert_eq!(store.microsoft_token().as_deref(), Some("refreshed"));
    // A /logout between the read and the refresh cleared the token.
    store.clear_microsoft_token();
    store.replace_microsoft_token("refreshed", "late");
    assert_eq!(store.microsoft_token(), None);
}

#[test]
fn a_database_from_a_newer_version_stops_the_start() {
    let folder = Folder::new("newer");
    drop(Store::open(&folder.database()).unwrap());
    let connection = Connection::open(folder.database()).unwrap();
    connection.pragma_update(None, "user_version", 2).unwrap();
    drop(connection);
    let Err(err) = Store::open(&folder.database()) else {
        panic!("a newer database opened");
    };
    let err: Box<dyn std::error::Error + Send + Sync> = Box::new(err);
    assert_eq!(
        err.to_string(),
        "/config/hybridge.db has schema version 2, but this Hybridge knows only up to 1, so \
         start the newer Hybridge that wrote it"
    );
}

fn backups(folder: &Folder) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(&folder.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".bak"))
        .collect();
    names.sort();
    names
}

#[test]
fn a_fresh_or_current_database_gets_no_copy() {
    let folder = Folder::new("no-backup");
    drop(Store::open(&folder.database()).unwrap());
    drop(Store::open(&folder.database()).unwrap());
    assert_eq!(backups(&folder), Vec::<String>::new());
}

#[test]
fn only_the_bridge_user_can_read_the_database() {
    let folder = Folder::new("mode");
    let store = Store::open(&folder.database()).unwrap();
    store.save_microsoft_token("secret");
    let mode = std::fs::metadata(folder.database())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn last_seen_survives_a_restart() {
    let folder = Folder::new("last-seen");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).last_seen, []);
    let seen = |uuid: PlayerUuid, at: u64| Seen {
        uuid,
        at: UNIX_EPOCH + Duration::from_secs(at),
    };
    let steve = uuid("8667ba71b85a4004af54457a9734eed7");
    let polarblunk = uuid("02dc5178f7ec425484011a57a7442a2f");
    save(
        &store,
        Part::LastSeen(vec![
            seen(steve, 1_700_000_000),
            seen(polarblunk, 1_700_000_100),
        ]),
    );
    save(&store, Part::LastSeen(vec![seen(steve, 1_700_000_200)]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).last_seen, [seen(steve, 1_700_000_200)]);
}

#[test]
fn player_names_survive_a_restart() {
    let folder = Folder::new("player-names");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).player_names, []);
    let named = |uuid: PlayerUuid, name: &str, at: u64| PlayerName {
        uuid,
        name: name.into(),
        at: UNIX_EPOCH + Duration::from_secs(at),
    };
    let steve = uuid("8667ba71b85a4004af54457a9734eed7");
    let polarblunk = uuid("02dc5178f7ec425484011a57a7442a2f");
    let other = uuid("0123456789abcdef0123456789abcdef");
    save(
        &store,
        Part::PlayerNames(vec![
            named(steve, "Steve", 1_700_000_000),
            named(polarblunk, "PolarBlunk", 1_700_000_100),
        ]),
    );
    save(
        &store,
        Part::PlayerNames(vec![
            named(steve, "Alex", 1_700_000_200),
            named(other, "polarblunk", 1_700_000_300),
        ]),
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).player_names,
        [
            named(steve, "Alex", 1_700_000_200),
            named(other, "polarblunk", 1_700_000_300)
        ]
    );
}

#[test]
fn the_waitlist_survives_a_restart() {
    let folder = Folder::new("waitlist");
    let store = Store::open(&folder.database()).unwrap();
    let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    assert_eq!(store.kept(now).waitlist, WaitlistState::default());
    let sign_up = MessageRef {
        channel: member(50),
        message: member(1_234_567_890_123_456_789),
    };
    let offer = |left: u64, dm| Offer {
        member: member(6),
        uuid: uuid("8667ba71b85a4004af54457a9734eed7"),
        left: Duration::from_secs(left),
        dm,
    };
    let waitlist = WaitlistState {
        queue: vec![member(9), member(7), member(8)],
        sign_up: Some(sign_up),
        offers: vec![offer(3600, Some(sign_up))],
    };
    store.save(&Part::Waitlist(waitlist.clone()), now).unwrap();
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    // A restart 10 minutes later leaves 50 minutes of the offer.
    let later = now + Duration::from_secs(600);
    assert_eq!(
        store.kept(later).waitlist,
        WaitlistState {
            offers: vec![offer(3000, Some(sign_up))],
            ..waitlist.clone()
        }
    );
    assert_eq!(
        store.kept(now + Duration::from_secs(7200)).waitlist.offers,
        [offer(0, Some(sign_up))],
        "an offer that ended while the bridge was off"
    );
    store
        .save(&Part::Waitlist(WaitlistState::default()), now)
        .unwrap();
    assert_eq!(store.kept(now).waitlist, WaitlistState::default());
}

#[test]
fn the_motd_schedule_survives_a_restart() {
    let folder = Folder::new("motd-schedule");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).motd_schedule, None);
    let at = |seconds: u64| UNIX_EPOCH + Duration::from_secs(seconds);
    let scheduled = MotdSchedule {
        lines: vec!["Event at 8!".into(), "Bring: a sword".into()],
        start: at(1_700_000_000),
        end: Some(at(1_700_003_600)),
        officer: member(1_234_567_890_123_456_789),
        previous: None,
    };
    save(&store, Part::MotdSchedule(Some(scheduled.clone())));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).motd_schedule.as_ref(), Some(&scheduled));
    // A started schedule without an end, whose MOTD before was empty.
    let started = MotdSchedule {
        end: None,
        previous: Some(Vec::new()),
        ..scheduled.clone()
    };
    save(&store, Part::MotdSchedule(Some(started.clone())));
    assert_eq!(kept(&store).motd_schedule, Some(started));
    let restored = MotdSchedule {
        previous: Some(vec!["Welcome!".into()]),
        ..scheduled
    };
    save(&store, Part::MotdSchedule(Some(restored.clone())));
    assert_eq!(kept(&store).motd_schedule, Some(restored));
    save(&store, Part::MotdSchedule(None));
    assert_eq!(kept(&store).motd_schedule, None);
}

#[test]
fn join_dates_survive_a_restart_by_uuid() {
    let folder = Folder::new("join-dates");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).join_dates, []);
    let date = |uuid: PlayerUuid, joined: u64, celebrated: Option<u64>| JoinDate {
        uuid,
        joined: UNIX_EPOCH + Duration::from_secs(joined),
        celebrated: celebrated.map(|at| UNIX_EPOCH + Duration::from_secs(at)),
    };
    let steve = uuid("8667ba71b85a4004af54457a9734eed7");
    let polarblunk = uuid("02dc5178f7ec425484011a57a7442a2f");
    save(
        &store,
        Part::JoinDates(vec![date(steve, 1_700_000_000, None)]),
    );
    save(
        &store,
        Part::JoinDates(vec![
            date(steve, 1_700_000_000, Some(1_731_546_000)),
            date(polarblunk, 1_600_000_000, None),
        ]),
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).join_dates,
        [
            date(steve, 1_700_000_000, Some(1_731_546_000)),
            date(polarblunk, 1_600_000_000, None)
        ]
    );
}

#[test]
fn rank_rules_in_their_order_and_the_last_run_survive_a_restart() {
    let folder = Folder::new("rank-rules");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).rank_rules, []);
    assert_eq!(kept(&store).last_rank_run, None);
    let rule = |rank: &str, experience, days, level| RankRule {
        rank: rank.into(),
        experience,
        days,
        level,
    };
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(50_000), Some(30), Some(240)),
        rule("Hero", None, Some(365), None),
    ];
    save(
        &store,
        Part::RankRules(vec![rule("Old", None, Some(1), None)]),
    );
    save(&store, Part::RankRules(rules.clone()));
    let run = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    save(&store, Part::LastRankRun(Some(run)));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).rank_rules, rules);
    assert_eq!(kept(&store).last_rank_run, Some(run));
    save(&store, Part::LastRankRun(None));
    assert_eq!(kept(&store).last_rank_run, None);
}

#[test]
fn the_last_skyblock_version_survives_a_restart() {
    let folder = Folder::new("skyblock-version");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).skyblock_version, None);
    save(&store, Part::SkyBlockVersion(Some("0.28.0.11".into())));
    save(&store, Part::SkyBlockVersion(Some("0.28.0.12".into())));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).skyblock_version.as_deref(), Some("0.28.0.12"));
}

#[test]
fn departures_keep_every_row_across_a_restart() {
    let folder = Folder::new("departures");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).departures, []);
    let steve = uuid("8667ba71b85a4004af54457a9734eed7");
    let departure = |at: u64, kick: Option<Kick>| Departure {
        uuid: steve,
        at: UNIX_EPOCH + Duration::from_secs(at),
        kick,
    };
    let rows = [
        departure(1_600_000_000, None),
        departure(
            1_650_000_000,
            Some(Kick::Game {
                by: Some(uuid("ec561538f3fd461daff5086b22154bce")),
            }),
        ),
        departure(1_660_000_000, Some(Kick::Game { by: None })),
        departure(
            1_700_000_000,
            Some(Kick::Discord {
                officer: member(1_234_567_890_123_456_789),
                reason: "spam".into(),
            }),
        ),
    ];
    save(&store, Part::Departures(rows[..1].to_vec()));
    save(&store, Part::Departures(rows.to_vec()));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).departures, rows);
}

#[test]
fn a_failed_write_reports_its_error_and_keeps_nothing() {
    let folder = Folder::new("no-journal");
    let store = Store::open(&folder.database()).unwrap();
    let ban = Ban {
        uuid: uuid("8667ba71b85a4004af54457a9734eed7"),
        reason: "griefing".into(),
        officer: member(1),
        at: UNIX_EPOCH,
        until: None,
    };
    // SQLite cannot create its journal where a folder has the journal's name.
    let journal = folder.0.join("hybridge.db-journal");
    std::fs::create_dir(&journal).unwrap();
    let Err(err) = store.save(&Part::Bans(vec![ban.clone()]), UNIX_EPOCH) else {
        panic!("a write went through without a journal");
    };
    assert_eq!(err.to_string(), "disk I/O error");
    std::fs::remove_dir(&journal).unwrap();
    assert_eq!(kept(&store).bans, []);
    save(&store, Part::Bans(vec![ban.clone()]));
    assert_eq!(kept(&store).bans, [ban]);
}
