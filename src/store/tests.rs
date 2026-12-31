use std::path::PathBuf;

use opentelemetry::trace::Status;
use tracing::{Dispatch, Instrument, dispatcher, info_span};

use super::*;
use crate::bridge::tests::{ALEX, STEVE, player_uuid};
use crate::bridge::{
    Ban, BanCard, DailyLimit, Downtime, HeadArt, InactivityGrace, InactivityNotice, LimitUse,
    MessageRef, MotdSchedule, Offer, PendingApproval, RankRule, Recommended, RolePermissions,
    WaitlistState,
};
use crate::microsoft_login::blocking;
use crate::telemetry::test_spans::{exporting, statuses};

// Each test gets its own folder, so the tests can run at the same time.
pub(crate) struct Folder(pub(crate) PathBuf);

impl Folder {
    pub(crate) fn new(name: &str) -> Self {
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

pub(super) fn member(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

// Only mutes and offers count their time from the clock, and their tests pass it.
pub(super) fn kept(store: &Store) -> Kept {
    store.kept(UNIX_EPOCH).unwrap()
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
        left_to_officer: false,
        accounts: [].into(),
    };
    let steve = Ban {
        left_to_officer: true,
        accounts: [member(9), member(1_234_567_890_123_456_789)].into(),
        ..ban(STEVE, None)
    };
    let alex = ban(ALEX, Some(1_702_592_000));
    save(&store, Part::Bans(vec![steve.clone()]));
    save(&store, Part::Bans(vec![steve.clone(), alex.clone()]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).bans, [steve, alex]);
}

#[test]
fn ban_cards_survive_a_restart() {
    let folder = Folder::new("ban-cards");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).ban_cards, []);
    let card = |uuid: PlayerUuid, message: u64| BanCard {
        uuid,
        post: MessageRef {
            channel: member(43),
            message: member(message),
        },
    };
    let (steve, alex) = (card(STEVE, 1_234_567_890_123_456_789), card(ALEX, 2));
    save(&store, Part::BanCards(vec![steve.clone()]));
    save(&store, Part::BanCards(vec![steve.clone(), alex.clone()]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).ban_cards, [steve, alex]);
    save(&store, Part::BanCards(Vec::new()));
    assert_eq!(kept(&store).ban_cards, []);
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
fn inactivity_graces_survive_a_restart() {
    let folder = Folder::new("inactivity-graces");
    let store = Store::open(&folder.database()).unwrap();
    let grace = |id: u64, until: u64| InactivityGrace {
        member: member(id),
        until: UNIX_EPOCH + Duration::from_secs(until),
    };
    let steve = grace(1_234_567_890_123_456_789, 1_702_592_000);
    let alex = grace(8, 1_702_600_000);
    let part = Part::InactivityGraces;
    save(&store, part(vec![grace(7, 1_702_500_000)]));
    save(&store, part(vec![steve.clone(), alex.clone()]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).inactivity_graces, [steve, alex]);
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
        turned_off: Vec::new(),
        rank_ceiling: Some("Senior Member".into()),
    };
    let sister_officers = RolePermissions {
        role: member(8),
        commands: vec!["forcelink".into()],
        turned_off: vec!["invite".into(), "kick".into()],
        rank_ceiling: Some("Officer".into()),
    };
    let trial = RolePermissions {
        role: member(9),
        commands: vec!["mute".into()],
        turned_off: Vec::new(),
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
        Some(player_uuid("0123456789abcdef0123456789abcdef")),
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
fn the_waitlist_survives_a_restart() {
    let folder = Folder::new("waitlist");
    let store = Store::open(&folder.database()).unwrap();
    let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    assert_eq!(store.kept(now).unwrap().waitlist, WaitlistState::default());
    let sign_up = MessageRef {
        channel: member(50),
        message: member(1_234_567_890_123_456_789),
    };
    let offer = |left: u64, dm| Offer {
        member: member(6),
        uuid: STEVE,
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
        store.kept(later).unwrap().waitlist,
        WaitlistState {
            offers: vec![offer(3000, Some(sign_up))],
            ..waitlist.clone()
        }
    );
    assert_eq!(
        store
            .kept(now + Duration::from_secs(7200))
            .unwrap()
            .waitlist
            .offers,
        [offer(0, Some(sign_up))],
        "an offer that ended while the bridge was off"
    );
    store
        .save(&Part::Waitlist(WaitlistState::default()), now)
        .unwrap();
    assert_eq!(store.kept(now).unwrap().waitlist, WaitlistState::default());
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
        ..RankRule::default()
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
    let twice = vec![
        rule("Member", None, Some(1), None),
        rule("MEMBER", None, Some(2), None),
    ];
    save(&store, Part::RankRules(twice));
    let days: Vec<_> = kept(&store)
        .rank_rules
        .iter()
        .map(|rule| rule.days)
        .collect();
    assert_eq!(days, [Some(2)]);
}

#[test]
fn the_downtimes_survive_a_restart() {
    let folder = Folder::new("downtimes");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).downtimes, []);
    let at = |seconds| UNIX_EPOCH + Duration::from_secs(seconds);
    let downtimes = vec![
        Downtime {
            since: at(1_700_000_000),
            until: Some(at(1_700_100_000)),
            clean_stop: true,
        },
        Downtime {
            since: at(1_700_200_000),
            until: None,
            clean_stop: false,
        },
    ];
    save(&store, Part::Downtimes(downtimes.clone()));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).downtimes, downtimes);
    save(&store, Part::Downtimes(Vec::new()));
    assert_eq!(kept(&store).downtimes, []);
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
fn that_the_bridge_account_was_in_a_guild_survives_a_restart() {
    let folder = Folder::new("been-in-guild");
    let store = Store::open(&folder.database()).unwrap();
    assert!(!kept(&store).been_in_guild);
    save(&store, Part::BeenInGuild(true));
    save(&store, Part::BeenInGuild(true));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert!(kept(&store).been_in_guild);
}

#[test]
fn the_pressed_recommended_items_survive_a_restart() {
    let folder = Folder::new("recommended-pressed");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).recommended_pressed, []);
    save(&store, Part::RecommendedPressed(vec![Recommended::ApiKey]));
    let pressed = vec![Recommended::OfficerRoles, Recommended::ApiKey];
    save(&store, Part::RecommendedPressed(pressed.clone()));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).recommended_pressed, pressed);
}

#[test]
fn the_bridge_server_survives_a_restart() {
    let folder = Folder::new("bridge-server");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).bridge_server, None);
    save(&store, Part::BridgeServer(Some(member(800))));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).bridge_server, Some(member(800)));
}

#[test]
fn the_server_that_the_bot_left_survives_a_restart() {
    let folder = Folder::new("left-server");
    let store = Store::open(&folder.database()).unwrap();
    save(&store, Part::LeftServer(Some(member(800))));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).left_server, Some(member(800)));
    save(&store, Part::LeftServer(None));
    assert_eq!(kept(&store).left_server, None);
}

#[test]
fn the_art_of_the_uploaded_emojis_survives_a_restart() {
    let folder = Folder::new("emoji-art");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).mark_art, []);
    assert_eq!(kept(&store).head_art, []);
    let online = (member(1_234_567_890_123_456_789), "0f3a9c2e81b7d465".into());
    let offline = (member(8), "77aa00ff11ee22dd".into());
    save(&store, Part::MarkArt(vec![offline.clone()]));
    save(&store, Part::MarkArt(vec![online.clone(), offline.clone()]));
    let head = HeadArt {
        emoji: member(1_174_109_840_998_400_077),
        art: "c0ffee00c0ffee00".into(),
        checked: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
    };
    save(&store, Part::HeadArt(vec![head.clone()]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).mark_art, [offline, online]);
    assert_eq!(kept(&store).head_art, [head]);
}

#[test]
fn the_announced_version_survives_a_restart() {
    let folder = Folder::new("announced-version");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).announced_version, None);
    save(&store, Part::AnnouncedVersion(Some("0.1.9".into())));
    save(&store, Part::AnnouncedVersion(Some("0.1.10".into())));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).announced_version.as_deref(), Some("0.1.10"));
}

#[tokio::test]
async fn a_failed_write_of_the_microsoft_token_marks_the_login() {
    let folder = Folder::new("no-journal-in-a-login");
    let store = Store::open(&folder.database()).unwrap();
    std::fs::create_dir(folder.0.join("hybridge.db-journal")).unwrap();
    let (exporter, _guard) = exporting();
    // The subscriber of main is global, and the one of a test holds for its own thread only.
    let subscriber = dispatcher::get_default(Dispatch::clone);
    let write = blocking(&store, move |store| {
        dispatcher::with_default(&subscriber, || store.replace_microsoft_token("old", "new"));
    });
    write.instrument(info_span!("microsoft_login")).await;
    let failed = Status::error("Error code 266: disk I/O error");
    assert_eq!(statuses(&exporter), [("microsoft_login".into(), failed)]);
}
