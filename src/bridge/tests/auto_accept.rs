use super::invite_ranks::ranked_guild;
use super::join_requests::{
    HYPIXEL_POLARBLUNK, JOINED, NO_STATS, NOT_BANNED, NOT_LINKED, READ, REQUEST,
    polarblunk_request, request_post,
};
use super::lookups::POLARBLUNK_LEVEL;
use super::members_page::fetches;
use super::members_page::{feed, list_of, listed};
use super::moderation::OFFICER;
use super::player_links::{MOJANG_POLARBLUNK, MOJANG_STEVE, link};
use super::request_causes::{logged, named_player};
use super::*;

pub(super) fn auto_accept(min_level: u16) -> (Settings, Kept) {
    (
        settings().with_auto_accept(true).with_min_level(min_level),
        Kept {
            links: vec![link(8, "Steve"), link(9, "PolarBlunk")],
            ..Kept::default()
        },
    )
}

// The audit entry of an auto-accept of Steve or PolarBlunk, `at` seconds after the start.
pub(super) fn accept_audit(player: &str, reason: &str, reply: &str, color: u32, at: u64) -> Action {
    let title = if color == GREEN {
        "Join request accepted"
    } else {
        "Auto-accept"
    };
    let uuid = if player == "Steve" { STEVE } else { POLARBLUNK };
    let facts = [("Player", player), ("Reason", reason)];
    entry_at(title, reply, color, Some(uuid), &facts, at)
}

// The bans and the links go by UUID, so Steve's request waits for Mojang.
pub(super) fn steve_requests(core: &mut Core, now: Instant) -> Vec<Action> {
    assert_eq!(
        core.handle(line(REQUEST), now),
        [Action::Fetch(Fetch::UuidOfName("steve".into()))]
    );
    let mojang = fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
    without_saves(core.handle(mojang, now))
}

#[test]
fn auto_accept_takes_a_linked_player_and_writes_an_audit_entry() {
    let (mut core, now) = connected_core_with(auto_accept(0));
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    assert_eq!(
        steve_requests(&mut core, now),
        [Action::SendInGame(format!("g accept {STEVE}"))]
    );
    assert_eq!(
        core.handle(line(JOINED), now),
        [
            accept_audit("Steve", "Linked to <@8>, and not banned.", JOINED, GREEN, 2),
            Action::Save(Part::JoinDates(vec![JoinDate {
                uuid: STEVE,
                joined: wall(2),
                celebrated: None,
            }])),
            steve_joined(),
            Action::LogPlayer(PlayerLog::JoinedGuild(player_logs::steve())),
        ]
    );
}

#[test]
fn a_request_that_fails_a_check_goes_to_the_officers() {
    let no_link =
        "Auto-accept didn't take this player, because they have no linked Discord account.";
    let cases = [
        (
            "auto-accept off",
            false,
            vec![],
            vec![known(
                request_post("Steve", &[NOT_LINKED, NOT_BANNED], "", true),
                STEVE,
            )],
        ),
        (
            "no link",
            true,
            vec![],
            vec![known(
                request_post("Steve", &[NOT_LINKED, NOT_BANNED], no_link, true),
                STEVE,
            )],
        ),
        (
            "linked",
            true,
            vec![link(8, "Steve")],
            vec![Action::SendInGame(format!("g accept {STEVE}"))],
        ),
    ];
    for (label, on, links, expected) in cases {
        let (mut core, now) = connected_core_with((
            settings().with_auto_accept(on).with_lookups(false),
            Kept {
                links,
                ..Kept::default()
            },
        ));
        assert_eq!(
            untagged(steve_requests(&mut core, now)),
            expected,
            "{label}"
        );
    }
}

#[test]
fn the_minimum_skyblock_level_takes_one_lookup() {
    let cases = [
        (
            "level 539, at least 500",
            500,
            vec![Action::SendInGame(format!("g accept {POLARBLUNK}"))],
        ),
        (
            "level 539, at least 540",
            540,
            vec![known(
                request_post(
                    "PolarBlunk",
                    &[
                        "🔗 Linked to <@9>.",
                        NOT_BANNED,
                        "📈 SkyBlock level 539.",
                        NO_STATS,
                        READ,
                    ],
                    "Auto-accept didn't take this player, because their SkyBlock level is 539, below the minimum of 540.",
                    true,
                ),
                POLARBLUNK,
            )],
        ),
    ];
    for (label, min_level, expected) in cases {
        let (mut core, now) = connected_core_with(auto_accept(min_level));
        assert_eq!(
            core.handle(polarblunk_request(), now),
            [Action::Fetch(Fetch::UuidOfName("polarblunk".into()))],
            "{label}"
        );
        assert_eq!(
            without_saves(core.handle(
                fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
                now
            )),
            [
                logged(
                    "profiles",
                    HypixelKey::Application,
                    Cause::JoinRequest(named_player("PolarBlunk"))
                ),
                Action::Fetch(Fetch::Profiles(POLARBLUNK)),
            ],
            "{label}"
        );
        let profiles = fetched(Fetch::Profiles(POLARBLUNK), HYPIXEL_POLARBLUNK);
        assert_eq!(
            without_player_history(untagged(core.handle(profiles, now))),
            expected,
            "{label}"
        );
    }
    let (mut core, now) = connected_core_with(auto_accept(500));
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    core.handle(polarblunk_request(), now);
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
        now,
    );
    core.handle(
        fetched(Fetch::Profiles(POLARBLUNK), HYPIXEL_POLARBLUNK),
        now,
    );
    let joined = "[MVP+] PolarBlunk joined the guild!";
    assert_eq!(
        core.handle(line(joined), now)[0],
        accept_audit(
            "PolarBlunk",
            "Linked to <@9>, not banned, and SkyBlock level 539 of at least 500.",
            joined,
            GREEN,
            2
        )
    );
}

#[test]
fn with_only_a_guild_key_the_officers_read_why_the_level_is_missing() {
    let (settings, mut kept) = auto_accept(100);
    kept.player_names = player_links::directory_knows(&["Steve"]);
    let settings = settings.with_lookups(false).with_guild_key(true);
    let (mut core, now) = settled_core_with((settings, kept));
    assert_eq!(
        untagged(without_saves(core.handle(line(REQUEST), now))),
        [known(
            request_post(
                "Steve",
                &[
                    "🔗 Linked to <@8>.",
                    NOT_BANNED,
                    "📈 Couldn't check the SkyBlock level. The bridge's Guild key reads only guild members. The person who hosts the bridge can set an API key too.",
                ],
                "Auto-accept didn't take this player, because the Guild key reads only guild members and the API key is missing.",
                true
            ),
            STEVE
        )]
    );
}

#[test]
fn a_level_that_cannot_be_checked_leaves_the_request_to_the_officers() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = auto_accept(100);
        (settings.with_lookups(false), kept)
    });
    assert_eq!(
        untagged(steve_requests(&mut core, now)),
        [known(
            request_post(
                "Steve",
                &["🔗 Linked to <@8>.", NOT_BANNED],
                "Auto-accept didn't take this player, because there's no Hypixel API key to check the SkyBlock level.",
                true
            ),
            STEVE
        )]
    );
    let (mut core, now) = connected_core_with(auto_accept(100));
    core.handle(line(REQUEST), now);
    let unknown = Event::Fetched(Fetched {
        fetch: Fetch::UuidOfName("steve".into()),
        result: Err("timed out".into()),
    });
    // Without the UUID, the link cannot be found either.
    assert_eq!(
        untagged(core.handle(unknown, now)),
        [request_post(
            "Steve",
            &[
                NOT_LINKED,
                NOT_BANNED,
                "📈 Couldn't check the SkyBlock level. The Mojang API is not available. Try again later.",
            ],
            "",
            true
        )]
    );
}

#[test]
fn auto_accept_never_takes_a_banned_player() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = auto_accept(0);
        (
            settings.with_lookups(false),
            Kept {
                bans: vec![ban_of(STEVE)],
                ..kept
            },
        )
    });
    assert_eq!(
        core.handle(line(REQUEST), now),
        [Action::Fetch(Fetch::UuidOfName("steve".into()))]
    );
    assert_eq!(
        untagged(without_saves(core.handle(
            fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
            now
        ))),
        [known(
            request_post(
                "Steve",
                &["🔗 Linked to <@8>.", "🚫 Banned: griefing",],
                "",
                false
            ),
            STEVE
        )]
    );
    let (mut core, now) = connected_core_with({
        let (settings, kept) = auto_accept(0);
        (
            settings,
            Kept {
                bans: vec![ban_of(POLARBLUNK)],
                ..kept
            },
        )
    });
    core.handle(line(REQUEST), now);
    assert_eq!(
        without_saves(core.handle(
            fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
            now
        )),
        [Action::SendInGame(format!("g accept {STEVE}"))],
        "another player's ban"
    );
}

fn ban_of(uuid: PlayerUuid) -> Ban {
    Ban {
        uuid,
        reason: "griefing".into(),
        officer: OFFICER,
        at: std::time::UNIX_EPOCH,
        until: None,
        left_to_officer: false,
        accounts: [].into(),
    }
}

#[test]
fn hypixels_refusal_of_an_auto_accept_goes_into_the_audit_entry() {
    let (mut core, now) = settled_core_with(auto_accept(0));
    steve_requests(&mut core, now);
    let full = "Your guild is full!";
    assert_eq!(
        core.handle(line(full), now),
        [accept_audit(
            "Steve",
            "Linked to <@8>, and not banned.",
            full,
            RED,
            3
        )]
    );
    core.handle(line(REQUEST), now);
    core.handle(Event::Tick, now + Duration::from_secs(1));
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(11)),
        [accept_audit(
            "Steve",
            "Linked to <@8>, and not banned.",
            "Hypixel did not answer.",
            YELLOW,
            14
        )]
    );
}

// From Hypixel's rejections of a guild command, not captured for /g accept.
pub(super) const NO_INVITES: &str = "You do not have permission to invite players!";
const DISABLED: &str = "> ⚠️ **Auto-accept is off** until the bridge account's rank has Invite members. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.";
const PROBLEM: &str =
    "↳ ⚠️ **Auto-accept is off** until the bridge account's rank has Invite members.";

fn joining_page(core: &mut Core, now: Instant) -> String {
    let opened = core.handle(
        super::panel::member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let panel = opened.iter().find_map(|action| match action {
        Action::PanelRespond {
            response: PanelResponse::Open(panel),
            ..
        } => Some(panel),
        _ => None,
    });
    super::panel::text(panel.expect("the page"))
}

pub(super) fn accepts(actions: &[Action]) -> bool {
    actions.contains(&Action::SendInGame(format!("g accept {STEVE}")))
}

#[test]
fn auto_accept_refused_for_a_permission_stops_until_checked_again() {
    let (settings, kept) = auto_accept(0);
    let (mut core, now) = settled_core_with((settings.with_lookups(false), kept));
    assert!(accepts(&steve_requests(&mut core, now)));
    assert_eq!(
        core.handle(line(NO_INVITES), now),
        [accept_audit(
            "Steve",
            "Linked to <@8>, and not banned.",
            NO_INVITES,
            RED,
            3
        )]
    );
    let later = now + Duration::from_secs(60);
    let request = untagged(core.handle(line(REQUEST), later));
    assert_eq!(
        request,
        [known(
            request_post("Steve", &["🔗 Linked to <@8>.", NOT_BANNED], "", true),
            STEVE
        )]
    );
    assert!(joining_page(&mut core, later).contains(DISABLED));
    let checked = core.handle(
        super::panel::panel_press("check_again:joining", &[], "b1"),
        later,
    );
    assert!(
        !super::panel::text(super::panel::panel_of(&checked)).contains("Disabled"),
        "{checked:?}"
    );
    let request = core.handle(line(REQUEST), later);
    assert!(accepts(&sends_over_time(&mut core, request, later)));
}

#[test]
fn the_overview_names_a_feature_that_hypixel_refused() {
    let (mut core, now) = settled_core_with(auto_accept(0));
    steve_requests(&mut core, now);
    core.handle(line(NO_INVITES), now);
    let overview = super::panel::text(&super::panel::open(&mut core, now));
    assert!(overview.contains(PROBLEM), "{overview}");
}

#[test]
fn auto_accept_tries_again_a_day_after_the_refusal_and_after_a_rank_change() {
    let (mut core, now) = settled_core_with(auto_accept(0));
    steve_requests(&mut core, now);
    core.handle(line(NO_INVITES), now);
    member_list_came(&mut core, now + Duration::from_secs(86_340));
    let almost = now + Duration::from_secs(86_399);
    assert!(joining_page(&mut core, almost).contains(DISABLED));
    let day = now + Duration::from_secs(86_400);
    assert!(!joining_page(&mut core, day).contains(DISABLED));
    assert!(accepts(&core.handle(line(REQUEST), day)));
    core.handle(line(NO_INVITES), day);
    assert!(joining_page(&mut core, day).contains(DISABLED));
    let promoted = "[VIP+] TIDEWATERRRRRRRR was promoted from Officer to Admin";
    core.handle(line(promoted), day);
    assert!(!joining_page(&mut core, day).contains(DISABLED));
}

// Role sync reads the member list every 6 hours.
fn read_list_at(core: &mut Core, started: Event, list: Vec<Event>, at: Instant) {
    let started = core.handle(started, at);
    let sent = sends_over_time(core, started, at);
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    feed(core, list, at + Duration::from_secs(6));
}

#[test]
fn auto_accept_tries_again_when_a_member_list_read_shows_a_new_rank() {
    let (settings, kept) = auto_accept(0);
    let synced = settings.with_verified_role(NonZeroU64::new(31));
    let (mut core, now) = connected_core_with((synced, kept));
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    feed(&mut core, ranked_guild(), now);
    all_permissions(&mut core, now);
    guild_info_sent(&mut core, now);
    // The list's fifth unknown name waits for the next Mojang window.
    core.handle(Event::Tick, now + Duration::from_secs(5));
    let refused = now + Duration::from_secs(60);
    steve_requests(&mut core, refused);
    core.handle(line(NO_INVITES), refused);
    let same = now + Duration::from_secs(6 * 3600);
    read_list_at(&mut core, Event::Tick, ranked_guild(), same);
    assert!(joining_page(&mut core, same).contains(DISABLED));
    let promoted = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[MVP++] Notch ●  ", &[false]),
        line(""),
        line("                             -- Admin --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
    ]);
    let later = same + Duration::from_secs(6 * 3600);
    read_list_at(&mut core, Event::Tick, promoted, later);
    assert!(!joining_page(&mut core, later).contains(DISABLED));
}

#[test]
fn a_lookup_and_auto_accept_of_one_player_share_one_fetch() {
    let (settings, kept) = auto_accept(500);
    let kept = Kept {
        player_names: player_links::directory_knows(&["Steve"]),
        ..kept
    };
    let (mut core, now) = connected_core_with((settings, kept));
    core.handle(polarblunk_request(), now);
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
        now,
    );
    let asked = core.handle(line("Guild > [VIP] Steve [Member]: !level PolarBlunk"), now);
    assert_eq!(fetches(&asked), [] as [&Fetch; 0]);
    let profiles = fetched(Fetch::Profiles(POLARBLUNK), HYPIXEL_POLARBLUNK);
    let actions = core.handle(profiles, now);
    let sent = sends_over_time(&mut core, actions, now);
    for line in [
        Action::SendInGame(format!("g accept {POLARBLUNK}")),
        gc(POLARBLUNK_LEVEL),
    ] {
        assert!(sent.contains(&line), "{sent:?}");
    }
}
