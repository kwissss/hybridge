use super::account_leaves::{KICKED, LEFT};
use super::members_page::{feed, list_of, listed, officer_opens};
use super::other_guild::{CONFIRM, press};
use super::player_links::directory_knows;
use super::*;

const TRANSFER: &str = "[MVP+] Steve transferred Guild Master rank to [VIP+] TIDEWATERRRRRRRR";
const REFUSAL: &str = "You must be in a guild to use this command!";
const HARBOR: &str = "Quiet Harbor Lanterns";
const RENAMED: &str = "Loud Harbor Lanterns";
const ACCOUNT: &str = "[VIP+] TIDEWATERRRRRRRR";
const STEVE: &str = "[MVP+] Steve";
const G_MEMBERS: &str = "g members";

// Without the small line, which has the time.
fn guild_master_alert() -> Action {
    let facts = [
        ("Effect", "Whoever controls the account controls the guild."),
        ("What to do", "Give the rank to a player you trust."),
    ];
    let header = "Bridge account is Guild Master";
    let mut card = log_card("⚠️", header, RED, None, &facts, 0);
    card.sections.pop();
    log_alert(AlertKind::GuildMaster, card)
}

// The first member is the Guild Master.
fn list_with(guild: &str, members: &[&str]) -> Vec<Event> {
    let mut rows = Vec::new();
    for (rank, members) in [("Guild Master", &members[..1]), ("Member", &members[1..])] {
        if !members.is_empty() {
            rows.push(line(&format!("                             -- {rank} --")));
            let names: String = (members.iter())
                .map(|member| format!("{member} ●  "))
                .collect();
            rows.push(listed(&names, &vec![true; members.len()]));
        }
    }
    let mut events = list_of(rows);
    events[1] = line(&format!("Guild Name: {guild}"));
    events
}

// The account and one other member are the guild, and one of them is its Guild Master.
fn list_of_two(guild: &str, other: &str, master: bool) -> Vec<Event> {
    match master {
        true => list_with(guild, &[ACCOUNT, other]),
        false => list_with(guild, &[other, ACCOUNT]),
    }
}

fn list(guild: &str, master: bool) -> Vec<Event> {
    list_of_two(guild, STEVE, master)
}

fn alerts(actions: Vec<Action>) -> Vec<Action> {
    (actions.into_iter())
        .filter_map(|mut action| match &mut action {
            Action::Alert {
                kind: AlertKind::GuildMaster,
                card,
                ..
            } => {
                card.sections.pop();
                Some(action)
            }
            _ => None,
        })
        .collect()
}

// Hypixel answers the read after the login with this list.
fn started(master: bool) -> (Core, Instant, Vec<Action>) {
    started_with(list(HARBOR, master))
}

fn started_with(list: Vec<Event>) -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = ready_core_with(Kept {
        player_names: directory_knows(&["Steve", "Alex", "Bob", "Carl", "Dave"]),
        ..Kept::default()
    });
    let actions = feed(&mut core, list, now);
    all_permissions(&mut core, now);
    let later = guild_info_answered(&mut core, now);
    (core, later, alerts(actions))
}

// Hypixel's answer to the next read of the member list, which goes out within 6 hours, and within
// 5 minutes outside a guild.
fn next_read(core: &mut Core, now: &mut Instant, answer: Vec<Event>) -> Vec<Action> {
    for _ in 0..=6 * 120 {
        *now += Duration::from_secs(30);
        let sent = sends(core.handle(Event::Tick, *now));
        if sent.contains(&Action::SendInGame(G_MEMBERS.into())) {
            return alerts(feed(core, answer, *now));
        }
    }
    panic!("no read of the member list");
}

#[test]
fn a_transfer_to_the_bridge_account_alerts_with_the_new_list() {
    for (case, guild) in [("the same name", HARBOR), ("a rename before", RENAMED)] {
        let (mut core, now, first) = started(false);
        assert_eq!(first, [], "{case}");
        let now = now + Duration::from_secs(60);
        let transferred = core.handle(line(TRANSFER), now);
        assert_eq!(sends(transferred), [Action::SendInGame(G_MEMBERS.into())]);
        let later = now + Duration::from_secs(1);
        let actions = feed(&mut core, list(guild, true), later);
        assert_eq!(alerts(actions), [guild_master_alert()], "{case}");
    }
}

// Hypixel may show the account another line for a transfer, or the bridge can miss it.
#[test]
fn the_alert_comes_once_for_each_time_that_a_list_shows_the_account_as_the_new_guild_master() {
    for (case, lists, alerted) in [
        (
            "a new rank without a line",
            vec![false, true],
            vec![false, true],
        ),
        ("the first list after a start", vec![true], vec![false]),
        (
            "a start as the Guild Master",
            vec![true, true],
            vec![false, false],
        ),
        (
            "a second list with the same rank",
            vec![false, true, true],
            vec![false, true, false],
        ),
        (
            "a second transfer",
            vec![false, true, false, true],
            vec![false, true, false, true],
        ),
        (
            "a first transfer after a start as the Guild Master",
            vec![true, false, true],
            vec![false, false, true],
        ),
    ] {
        let (mut core, mut now, first) = started(lists[0]);
        let mut came = vec![first];
        for master in &lists[1..] {
            came.push(next_read(&mut core, &mut now, list(HARBOR, *master)));
        }
        let expected: Vec<Vec<Action>> = (alerted.iter())
            .map(|alerted| Vec::from_iter(alerted.then(guild_master_alert)))
            .collect();
        assert_eq!(came, expected, "{case}");
    }
}

// Only the members show whether a list with another name is of the same guild.
#[test]
fn a_transfer_in_a_renamed_guild_alerts_while_half_of_the_other_members_are_in_it() {
    let (alex, bob, carl, dave) = ("[VIP] Alex", "[VIP] Bob", "[VIP] Carl", "[VIP] Dave");
    // The player directory knows neither name.
    let (old_name, new_name) = ("[VIP] OldLantern", "[VIP] NewLantern");
    for (case, before, after, alerted) in [
        (
            "the same members",
            vec![STEVE, ACCOUNT, alex],
            vec![ACCOUNT, STEVE, alex],
            true,
        ),
        (
            "half of the others",
            vec![STEVE, ACCOUNT, alex],
            vec![ACCOUNT, alex, bob, carl],
            true,
        ),
        (
            "fewer than half of the others",
            vec![STEVE, ACCOUNT, alex, bob],
            vec![ACCOUNT, alex, carl, dave],
            false,
        ),
        (
            "none of the others",
            vec![STEVE, ACCOUNT, alex],
            vec![ACCOUNT],
            false,
        ),
        (
            "a member without a UUID in both lists",
            vec![STEVE, ACCOUNT, alex, old_name],
            vec![ACCOUNT, alex, old_name],
            true,
        ),
        (
            "a member with a new name",
            vec![STEVE, ACCOUNT, alex],
            vec![ACCOUNT, new_name, alex],
            true,
        ),
    ] {
        let (mut core, mut now, first) = started_with(list_with(HARBOR, &before));
        assert_eq!(first, [], "{case}");
        let shown = next_read(&mut core, &mut now, list_with(RENAMED, &after));
        assert_eq!(
            shown,
            Vec::from_iter(alerted.then(guild_master_alert)),
            "{case}"
        );
    }
}

// A Guild Master can leave only after a transfer, so the account is the Guild Master of the old
// guild when everybody else left it.
#[test]
fn a_transfer_in_a_renamed_guild_alerts_when_the_last_other_member_left() {
    let (mut core, mut now, first) = started(false);
    assert_eq!(first, []);
    core.handle(line("[MVP+] Steve left the guild!"), now);
    let shown = next_read(&mut core, &mut now, list_with(RENAMED, &[ACCOUNT]));
    assert_eq!(shown, [guild_master_alert()]);
}

// The account can make a guild with the name of its old one.
#[test]
fn a_new_guild_whose_guild_master_is_the_bridge_account_gives_no_alert() {
    type Before = fn(&mut Core, &mut Instant);
    let harbor = (HARBOR, STEVE);
    let rows: [(&str, Before, (&str, &str), bool); 6] = [
        ("the same guild", |_, _| {}, harbor, true),
        ("another guild", |_, _| {}, ("MyGuild", "[VIP] Alex"), false),
        (
            "a leave",
            |core, now| {
                core.handle(line(LEFT), *now);
            },
            harbor,
            false,
        ),
        (
            "a leave that the bridge missed",
            |core, now| {
                let shown = next_read(core, now, vec![line(REFUSAL)]);
                assert_eq!(shown, []);
            },
            harbor,
            false,
        ),
        (
            "a list of the old guild after a kick",
            |core, now| {
                *now += Duration::from_secs(60);
                let opened = officer_opens(core, *now);
                assert_eq!(sends(opened), [Action::SendInGame(G_MEMBERS.into())]);
                core.handle(line(KICKED), *now);
                feed(core, list(HARBOR, false), *now);
            },
            harbor,
            false,
        ),
        (
            "another account, which was the Guild Master before",
            |core, now| {
                core.handle(account_login("Steve"), *now);
            },
            harbor,
            false,
        ),
    ];
    for (case, before, (guild, other), alerted) in rows {
        let (mut core, mut now, first) = started(false);
        assert_eq!(first, []);
        before(&mut core, &mut now);
        // Steve is the Guild Master of the list without the bridge account's transfer.
        let master = !case.starts_with("another account");
        let shown = next_read(&mut core, &mut now, list_of_two(guild, other, master));
        assert_eq!(
            shown,
            Vec::from_iter(alerted.then(guild_master_alert)),
            "{case}"
        );
        if guild != HARBOR {
            core.handle(press(CONFIRM, ADMIN_ROLE), now);
            assert_eq!(
                alerts(feed(&mut core, list_of_two(guild, other, master), now)),
                []
            );
        }
        // The new guild has a first list now, so a later transfer in it counts.
        next_read(&mut core, &mut now, list_of_two(guild, other, !master));
        let shown = next_read(&mut core, &mut now, list_of_two(guild, other, master));
        assert_eq!(shown, [guild_master_alert()], "{case}");
    }
}
