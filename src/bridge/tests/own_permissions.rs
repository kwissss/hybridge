use super::auto_accept::{NO_INVITES, accepts, auto_accept, steve_requests};
use super::feature_permissions::page;
use super::join_requests::REQUEST;
use super::panel::{click, text};
use super::*;

pub(super) const ONLINE_LINE_BACK: &str =
    "Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: The bridge is online.";
const READ: &str = "g mypermissions";
const FRAME: &str = "-----------------------------------------------------";

// captured 2026-12-19: the bridge account's answer as the Guild Master of the test guild.
pub(super) const GUILD_MASTER: [&str; 18] = [
    FRAME,
    "                      Guild Master Rank Permissions",
    " - Audit Log",
    " - Change Guild Discord",
    " - Change ranks",
    " - Guild Finder options",
    " - Guild Party",
    " - Guild Settings",
    " - Invite members",
    " - Kick Members",
    " - Modify Guild MOTD",
    " - Modify Guild Name",
    " - Modify Guild Tag",
    " - Mute Members",
    " - Officer Chat",
    " - View Stats",
    "",
    FRAME,
];

// captured 2026-12-19 as a Member of another guild, in the frame of the capture above.
const MEMBER: [&str; 4] = [
    FRAME,
    "Member Rank Permissions",
    " - Modify Guild MOTD",
    FRAME,
];

// captured 2026-12-19 in a real guild, with a made-up rank: a rank without any permission.
pub(super) const NO_PERMISSIONS: [&str; 4] = [
    FRAME,
    "                     Recruit Rank Permissions",
    "Your rank does not have any permissions!",
    FRAME,
];

const DISABLED: &str = "> ⚠️ **Auto-accept is off** until the bridge account's rank has Invite members. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.";

fn reads(actions: &[Action]) -> bool {
    actions.contains(&Action::SendInGame(READ.into()))
}

// The account logged in, and the member list showed it in a guild.
fn in_guild(start: impl Start) -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = connected_core_with(start);
    core.handle(account_login("KRISTIAAAAAAAAAN"), now);
    let listed = feed_online_list(&mut core, now);
    let sent = sends_over_time(&mut core, listed, now);
    (core, now + Duration::from_secs(6), sent)
}

fn answer(core: &mut Core, lines: &[&str], now: Instant) -> Vec<Action> {
    lines
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect()
}

// Hypixel answers the read of the bridge account's permissions with every permission, as for
// the Guild Master.
pub(super) fn all_permissions(core: &mut Core, now: Instant) {
    answer(core, &GUILD_MASTER, now);
}

// The same answer in one packet, as Hypixel sends a framed answer at times.
pub(super) fn all_permissions_packet() -> Event {
    line(&GUILD_MASTER.join("\n"))
}

pub(super) fn read_sent() -> Action {
    Action::SendInGame(READ.into())
}

// The online line coming back shows that the account can speak, not that it is in a guild.
#[test]
fn the_bridge_reads_its_permissions_once_the_member_list_shows_it_in_a_guild() {
    let (mut core, now) = connected_core();
    let mut actions = core.handle(account_login("KRISTIAAAAAAAAAN"), now);
    actions.extend(core.handle(line(ONLINE_LINE_BACK), now));
    assert!(!reads(&sends_over_time(&mut core, actions, now)));
    let later = now + Duration::from_secs(6);
    let listed = feed_online_list(&mut core, later);
    assert!(reads(&sends_over_time(&mut core, listed, later)));
}

#[test]
fn the_answer_is_read_as_the_guild_commands_output_and_goes_nowhere_else() {
    let (mut core, now, sent) = in_guild(settings());
    assert!(reads(&sent), "{sent:?}");
    assert_eq!(answer(&mut core, &GUILD_MASTER, now), []);
}

#[test]
fn a_permission_missing_from_the_list_turns_its_feature_off_before_anything_fails() {
    let (mut core, now, _) = in_guild(auto_accept(0));
    assert!(!page(&mut core, "joining", now).contains(DISABLED));
    let answered = answer(&mut core, &MEMBER, now);
    let [Action::EditPanel { panel, .. }] = answered.as_slice() else {
        panic!("{answered:?}");
    };
    assert!(text(panel).contains(DISABLED));
    assert!(!accepts(&steve_requests(&mut core, now)));
}

#[test]
fn a_rank_without_any_permission_turns_its_features_off() {
    let (mut core, now, _) = in_guild(auto_accept(0));
    assert!(!page(&mut core, "joining", now).contains(DISABLED));
    let answered = answer(&mut core, &NO_PERMISSIONS, now);
    let [Action::EditPanel { panel, .. }] = answered.as_slice() else {
        panic!("{answered:?}");
    };
    assert!(text(panel).contains(DISABLED));
    assert!(!accepts(&steve_requests(&mut core, now)));
}

// Hypixel refused Invite members, so auto-accept is off until a read lists it.
fn refused() -> (Core, Instant) {
    let (mut core, now, _) = in_guild(auto_accept(0));
    let later = now + Duration::from_secs(20);
    assert!(accepts(&steve_requests(&mut core, later)));
    core.handle(line(NO_INVITES), later);
    assert!(page(&mut core, "joining", later).contains(DISABLED));
    (core, later)
}

// The bridge logs in again, and the member list that it reads shows it in the guild.
fn reconnect(core: &mut Core, now: Instant) -> Instant {
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let connected = core.handle(Event::Connected(Side::Minecraft), now);
    let mut sent = sends_over_time(core, connected, now);
    let later = now + Duration::from_secs(6);
    let listed = feed_online_list(core, later);
    sent.extend(sends_over_time(core, listed, later));
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    assert!(reads(&sent), "{sent:?}");
    later + Duration::from_secs(6)
}

#[test]
fn a_read_that_lists_a_refused_permission_turns_its_feature_on_and_other_answers_change_nothing() {
    let rows: [(&str, &[&str], bool); 4] = [
        ("captured: the Guild Master's list", &GUILD_MASTER, false),
        (
            "captured: a refusal of another guild command",
            &["You must be the Guild Master to use that command!"],
            true,
        ),
        ("no answer", &[], true),
        (
            "a list that stops before its frame ends",
            &GUILD_MASTER[..10],
            true,
        ),
    ];
    for (label, lines, disabled) in rows {
        let (mut core, now) = refused();
        let at = reconnect(&mut core, now);
        answer(&mut core, lines, at);
        let after = at + Duration::from_secs(11);
        core.handle(Event::Tick, after);
        assert_eq!(
            page(&mut core, "joining", after).contains(DISABLED),
            disabled,
            "{label}"
        );
        if !disabled {
            assert!(accepts(&core.handle(line(REQUEST), after)), "{label}");
        }
    }
}

#[test]
fn check_again_reads_the_permissions() {
    let (mut core, now) = refused();
    let pressed = core.handle(click("check_again:joining", &[], "b1"), now);
    assert!(reads(&sends_over_time(&mut core, pressed, now)));
}

#[test]
fn the_bridge_reads_its_permissions_again_after_its_own_join() {
    let (mut core, now, _) = in_guild(settings());
    answer(&mut core, &GUILD_MASTER, now);
    core.handle(line(super::account_leaves::LEFT), now);
    let joined = core.handle(line(super::account_joins::JOINED), now);
    let sent = sends_over_time(&mut core, joined, now);
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    let later = now + Duration::from_secs(6);
    let listed = feed_online_list(&mut core, later);
    assert!(reads(&sends_over_time(&mut core, listed, later)));
}
