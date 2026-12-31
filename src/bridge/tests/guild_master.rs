use super::account_leaves::{KICKED, LEFT};
use super::members_page::{feed, list_of, listed, officer_opens};
use super::player_links::directory_knows;
use super::*;

const TRANSFER: &str = "[MVP+] Steve transferred Guild Master rank to [VIP+] TIDEWATERRRRRRRR";
const REFUSAL: &str = "You must be in a guild to use this command!";
const HARBOR: &str = "Quiet Harbor Lanterns";
const G_MEMBERS: &str = "g members";

fn guild_master_alert() -> Action {
    alert(
        AlertKind::GuildMaster,
        "The bridge account is now the Guild Master. Whoever controls the account controls the guild. Give the rank to a player you trust.",
        RED,
    )
}

// The account and Steve are the guild, and one of them is its Guild Master.
fn list(guild: &str, master: bool) -> Vec<Event> {
    let mut players = ["[MVP+] Steve ●  ", "[VIP+] TIDEWATERRRRRRRR ●  "];
    if master {
        players.reverse();
    }
    let mut events = list_of(vec![
        line("                             -- Guild Master --"),
        listed(players[0], &[true]),
        line("                             -- Member --"),
        listed(players[1], &[true]),
    ]);
    events[1] = line(&format!("Guild Name: {guild}"));
    events
}

fn alerts(actions: Vec<Action>) -> Vec<Action> {
    (actions.into_iter())
        .filter(|action| {
            matches!(
                action,
                Action::Alert {
                    kind: AlertKind::GuildMaster,
                    ..
                }
            )
        })
        .collect()
}

// Hypixel answers the read after the login with this list.
fn started(master: bool) -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = ready_core_with(Kept {
        player_names: directory_knows(&["Steve"]),
        ..Kept::default()
    });
    let actions = feed(&mut core, list(HARBOR, master), now);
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
    let (mut core, now, first) = started(false);
    assert_eq!(first, []);
    let now = now + Duration::from_secs(60);
    let transferred = core.handle(line(TRANSFER), now);
    assert_eq!(sends(transferred), [Action::SendInGame(G_MEMBERS.into())]);
    let later = now + Duration::from_secs(1);
    let actions = feed(&mut core, list(HARBOR, true), later);
    assert_eq!(alerts(actions), [guild_master_alert()]);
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

// The account can make a guild with the name of its old one.
#[test]
fn a_new_guild_whose_guild_master_is_the_bridge_account_gives_no_alert() {
    type Before = fn(&mut Core, &mut Instant);
    let rows: [(&str, Before, &str, bool); 6] = [
        ("the same guild", |_, _| {}, HARBOR, true),
        ("another guild", |_, _| {}, "MyGuild", false),
        (
            "a leave",
            |core, now| {
                core.handle(line(LEFT), *now);
            },
            HARBOR,
            false,
        ),
        (
            "a leave that the bridge missed",
            |core, now| {
                let shown = next_read(core, now, vec![line(REFUSAL)]);
                assert_eq!(shown, []);
            },
            HARBOR,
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
            HARBOR,
            false,
        ),
        (
            "another account, which was the Guild Master before",
            |core, now| {
                core.handle(account_login("Steve"), *now);
            },
            HARBOR,
            false,
        ),
    ];
    for (case, before, guild, alerted) in rows {
        let (mut core, mut now, first) = started(false);
        assert_eq!(first, []);
        before(&mut core, &mut now);
        // Steve is the Guild Master of the list without the bridge account's transfer.
        let master = !case.starts_with("another account");
        let shown = next_read(&mut core, &mut now, list(guild, master));
        assert_eq!(
            shown,
            Vec::from_iter(alerted.then(guild_master_alert)),
            "{case}"
        );
        // The new guild has a first list now, so a later transfer in it counts.
        next_read(&mut core, &mut now, list(guild, !master));
        let shown = next_read(&mut core, &mut now, list(guild, master));
        assert_eq!(shown, [guild_master_alert()], "{case}");
    }
}
