use super::auto_rank_runs::{logged_in_with, read_list};
use super::auto_ranks::{guild, list_with_dave, ranked_list, rule};
use super::game_lines::GUILD_MASTER;
use super::members_page::{BRIDGE_ACCOUNT, card_reads_guild, list_of, listed};
use super::next_ranks::{answer_card, answered, asked, member_start, start, with_guild_data};
use super::own_permissions::NO_PERMISSIONS;
use super::*;

const DAY: Duration = Duration::from_secs(86_400);

// What the run of the next day sends for Alex.
fn next_run(core: &mut Core, now: Instant) -> Vec<Action> {
    let due = now + DAY;
    let started = core.handle(Event::Tick, due);
    let (later, ended) = read_list(core, started, due, ranked_list());
    (sends_over_time(core, ended, later).into_iter())
        .filter(|sent| matches!(sent, Action::SendInGame(line) if line.contains(ALEX.as_str())))
        .collect()
}

// Hypixel answers no line of the check, so the run gives the rank again.
#[test]
fn the_next_daily_run_gives_the_rank_of_a_check_unless_it_asks_for_a_level() {
    let days = |rank, days| rule(rank, None, Some(days), None);
    let level = rule("Elite", None, None, Some(200));
    let cases = [
        (
            "met",
            vec![days("Elite", 231)],
            Some("Elite"),
            Some("Elite"),
        ),
        ("open", vec![days("Elite", 233)], None, None),
        (
            "both ranks",
            vec![days("Elite", 100), days("Officer", 200)],
            Some("Officer"),
            Some("Officer"),
        ),
        ("a level", vec![level], Some("Elite"), None),
        (
            "a level above the days",
            vec![days("Elite", 200), rule("Officer", None, None, Some(200))],
            Some("Officer"),
            Some("Elite"),
        ),
    ];
    for (name, higher, by_check, by_run) in cases {
        let rules = [vec![member_start()], higher].concat();
        let (mut core, now) = with_guild_data(start(rules));
        let card = answer_card(answered(&mut core, asked("Alex"), 20_000, now));
        let promise = by_check.map(|rank| format!("They get {rank} now."));
        let text = whole_text(&card);
        let said = text.lines().find(|line| line.starts_with("They get "));
        assert_eq!(said, promise.as_deref(), "{name}");
        let line = by_run.map(|rank| Action::SendInGame(format!("g setrank {ALEX} {rank}")));
        let sent = next_run(&mut core, now);
        assert_eq!(sent, line.into_iter().collect::<Vec<_>>(), "{name}");
    }
}

// Alex meets the condition of a rank. What is missing for another rank or about another member
// stops nothing.
#[test]
fn nextrank_promises_a_rank_only_when_the_bridge_can_give_it() {
    let days = |rank| rule(rank, None, Some(200), None);
    let elite = || vec![member_start(), days("Elite")];
    let open = |rules| with_guild_data(start(rules));
    // The guild data, which the rule of another rank needs, is over a day old.
    let old_guild_data = {
        let officer = rule("Officer", Some(9_000_000), None, None);
        let (mut core, now) = open(vec![member_start(), days("Elite"), officer]);
        let later = now + DAY + Duration::from_secs(60);
        let failed = fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 500, "", None);
        card_reads_guild(&mut core, failed, later);
        (core, later)
    };
    let listing = |rules, permissions: &[&str], list| {
        let (mut core, now, _) = logged_in_with(start(rules), permissions, list);
        card_reads_guild(
            &mut core,
            fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild()),
            now,
        );
        (core, now)
    };
    // The name of this rank has a character that no game line can name.
    let co_leader = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Co-Leader --"),
        listed("[VIP] Steve ●  ", &[false]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  ", &[false, false]),
    ]);
    let offline = {
        let (mut core, now) = open(elite());
        core.handle(Event::Disconnected(Side::Minecraft), now);
        (core, now)
    };
    let unknown_member = {
        let (mut core, now) = listing(elite(), &GUILD_MASTER, list_with_dave());
        let failed = fetched_with_limit(Fetch::UuidOfName("dave".into()), 404, "", None);
        core.handle(failed, now);
        (core, now)
    };
    let no_condition = vec![
        member_start(),
        rule("Elite", None, None, None),
        days("Officer"),
    ];
    let open_text = "**Alex**'s next rank is **Elite**.\n✅ 200 days in the guild (has **231**)";
    let cases = [
        (
            "no condition",
            open(no_condition),
            open_text.replace("Elite", "Officer"),
        ),
        (
            "old guild data",
            old_guild_data,
            format!("{}\nThey get Elite now.", open_text.replace("231", "232")),
        ),
        (
            "no permission",
            listing(elite(), &NO_PERMISSIONS, ranked_list()),
            open_text.into(),
        ),
        (
            "no line for the rank",
            listing(
                vec![member_start(), days("Co-Leader")],
                &GUILD_MASTER,
                co_leader,
            ),
            open_text.replace("Elite", "Co-Leader"),
        ),
        ("offline", offline, open_text.into()),
        (
            "an unknown member",
            unknown_member,
            format!("{open_text}\nThey get Elite now."),
        ),
    ];
    for (name, (mut core, now), text) in cases {
        let card = answer_card(core.handle(asked("Alex"), now));
        assert_eq!(whole_text(&card), text, "{name}");
        // The bridge answers no command in the game while it is offline there.
        if name == "offline" {
            continue;
        }
        let actions = core.handle(line("Guild > [MVP+] Alex [Member]: !nextrank"), now);
        let sent = sends_over_time(&mut core, actions, now);
        let ends = match text.ends_with("They get Elite now.") {
            true => " of 200 days in the guild. They get Elite now.",
            false => " of 200 days in the guild.",
        };
        let answered = (sent.iter())
            .any(|action| matches!(action, Action::SendInGame(line) if line.ends_with(ends)));
        assert!(answered, "{name}: {sent:?}");
    }
}
