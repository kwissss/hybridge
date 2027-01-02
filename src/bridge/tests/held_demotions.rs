// Promotions and demotions that wait, because the place of a rank in the guild is not known.
use super::auto_ranks::rule;
use super::coleweight_ranks::{placed, promotions};
use super::daily_run_requests::level_and_place;
use super::guild_keys::top_week;
use super::kept_guild_ranks::{all_three, guild_with_ranks, with_ranks};
use super::members_page::fetches;
use super::next_rank_promotions::{answered, check, failed};
use super::next_ranks::{asked, member_start};
use super::panel::{member_press, panel_of, panel_press, text};
use super::rank_graces::Read::{self, Place};
use super::rank_graces::{Guild, demoting};
use super::request_limits::throttled;
use super::*;

const NOBODY: [&str; 0] = [];
const READS: [(PlayerUuid, Read); 2] = [(STEVE, Place(3_000)), (CARL, Place(17_745))];

fn ladder() -> Vec<RankRule> {
    vec![
        member_start(),
        placed("Elite", 5_000),
        placed("Officer", 100),
    ]
}

// Steve is an officer below his place, and nobody holds Elite.
fn steve_falls(known: NamedRanks) -> Guild {
    let mut guild = nobody_is_elite(ladder(), known);
    guild.run(0, &READS);
    guild
}

fn nobody_is_elite(rules: Vec<RankRule>, known: NamedRanks) -> Guild {
    Guild::with(with_ranks(demoting(rules), known), "Officer", "Member")
}

fn alerts(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| matches!(action, Action::Alert { .. }))
        .collect()
}

fn held(at: u64) -> Action {
    let facts = [
        (
            "Reason",
            "Hybridge doesn't know the guild's ranks, so promotions and demotions can wait.",
        ),
        (
            "What to do",
            "Open the Automatic ranks page in `/config`, so that Hybridge reads them.",
        ),
    ];
    let card = log_card("📈", "Automatic ranks wait", YELLOW, None, &facts, at);
    log_alert(AlertKind::AutoRankUnknown, card)
}

#[test]
fn staff_get_one_alert_while_a_demotion_waits_for_the_ranks() {
    // The daily run does not give Elite here, so only the demotion waits for its place.
    let mut rules = ladder();
    rules[1] = level_and_place("Elite", 5_000);
    let mut guild = nobody_is_elite(rules, NamedRanks::default());
    for day in [0, 6] {
        assert_eq!(alerts(&guild.run(day, &READS)), Vec::<&Action>::new());
    }
    let ran = guild.run(7, &READS);
    assert_eq!(promotions(&ran), NOBODY);
    assert_eq!(alerts(&ran), [&held(604_816)]);
    for day in 8..=9 {
        assert_eq!(alerts(&guild.run(day, &READS)), Vec::<&Action>::new());
    }
    // Nobody could tell whether Steve still loses his rank, and the ranks are still unknown.
    guild.run(10, &[(STEVE, Read::Fails), READS[1]]);
    let ran = guild.run(11, &READS);
    assert_eq!(alerts(&ran), Vec::<&Action>::new());
    assert!(!fetches(&ran).contains(&&GUILD));
}

#[test]
fn a_demotion_that_does_not_wait_alerts_nobody() {
    let mut guild = steve_falls(all_three());
    let ran = guild.run(7, &READS);
    assert_eq!(promotions(&ran), ["Steve Elite"]);
    assert_eq!(alerts(&ran), Vec::<&Action>::new());
}

const GUILD: Fetch = Fetch::Guild(members_page::BRIDGE_ACCOUNT);

fn open_page(guild: &mut Guild) -> (String, Vec<Action>) {
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    let opened = guild.core.handle(open, guild.now);
    (text(panel_of(&opened)), opened)
}

fn page_now(guild: &mut Guild) -> String {
    let pressed = panel_press("auto_ranks:cancel", &[], "b1");
    text(panel_of(&guild.core.handle(pressed, guild.now)))
}

#[test]
fn the_page_says_that_a_demotion_waits_until_the_ranks_are_known() {
    let line = "> ⚠️ **A demotion waits** until Hybridge can read the guild's ranks. Open this \
                page again in 5 minutes.";
    let mut guild = steve_falls(NamedRanks::default());
    guild.run(7, &READS);
    // The page reads the guild, so the problem shows only after a failed read.
    let (page, opened) = open_page(&mut guild);
    assert!(fetches(&opened).contains(&&GUILD));
    assert!(!page.contains("A demotion waits"), "{page}");
    guild.core.handle(failed(&GUILD), guild.now);
    let page = page_now(&mut guild);
    assert!(page.contains(line), "{page}");
    open_page(&mut guild);
    guild.core.handle(guild_with_ranks(), guild.now);
    let page = page_now(&mut guild);
    assert!(!page.contains("A demotion waits"), "{page}");
    assert_eq!(promotions(&guild.run(8, &READS)), ["Steve Elite"]);
}

#[test]
fn nextrank_names_no_day_for_a_demotion_that_waits_for_the_ranks() {
    let waits = "Without a Coleweight place in the top 100, they lose Officer once Hybridge knows \
                 the guild's ranks.";
    let next_run =
        "Without a Coleweight place in the top 100, they lose Officer with the next daily run.";
    // Place 5,001 is too low for Elite too, so that demotion can skip nothing.
    let too_low = [(STEVE, Place(5_001)), READS[1]];
    for (known, reads, expected) in [
        (NamedRanks::default(), READS, waits),
        (all_three(), READS, next_run),
        (NamedRanks::default(), too_low, next_run),
    ] {
        let mut guild = steve_falls(known);
        // The next daily run starts an hour after the end of the grace period.
        let sixth = guild.first + Duration::from_secs(6 * 86_400 + 3_600);
        let started = guild.core.handle(Event::Tick, sixth);
        guild.run_on(sixth, started, &reads);
        let now = guild.first + Duration::from_secs(7 * 86_400);
        let checked = check(&mut guild.core, asked("Steve"), &failed, now);
        let card = answered(&checked);
        assert_eq!(card.lines().last(), Some(expected), "{reads:?}");
    }
}

// All members are in the guild for 231 days, and Carl is a member here.
#[test]
fn staff_get_one_alert_while_a_promotion_waits_for_the_ranks() {
    let days = vec![member_start(), rule("Elite", None, Some(200), None)];
    let mut guild = nobody_is_elite(days, NamedRanks::default());
    let ran = guild.run(0, &[]);
    assert_eq!(promotions(&ran), NOBODY);
    assert_eq!(alerts(&ran), [&held(10)]);
    assert_eq!(alerts(&guild.run(1, &[])), Vec::<&Action>::new());

    let line = "> ⚠️ **Promotions wait** until Hybridge can read the guild's ranks. Open this \
                page again in 5 minutes.";
    let (page, _) = open_page(&mut guild);
    assert!(!page.contains("Promotions wait"), "{page}");
    guild.core.handle(failed(&GUILD), guild.now);
    let page = page_now(&mut guild);
    assert!(page.contains(line), "{page}");
    // A limit of Hypixel drops the read when only a person waited for it, so nothing reads the ranks
    // now.
    guild.now += Duration::from_secs(300);
    let asked = guild.core.handle(top_week(), guild.now);
    assert!(fetches(&asked).contains(&&GUILD), "{asked:?}");
    guild.core.handle(throttled(GUILD, 240), guild.now);
    let page = page_now(&mut guild);
    assert!(page.contains(line), "{page}");
    let removed = panel_press("auto_ranks:choose:Elite", &[], "b2");
    let page = text(panel_of(&guild.core.handle(removed, guild.now)));
    assert!(!page.contains("Promotions wait"), "{page}");
    open_page(&mut guild);
    guild.core.handle(guild_with_ranks(), guild.now);
    let page = page_now(&mut guild);
    assert!(!page.contains("Promotions wait"), "{page}");
    let ran = guild.run(2, &[]);
    assert_eq!(promotions(&ran), ["Alex Elite", "Bob Elite", "Carl Elite"]);
    assert_eq!(alerts(&ran), Vec::<&Action>::new());

    // Only !nextrank gives a rank with a level.
    let level = vec![member_start(), rule("Elite", None, None, Some(200))];
    let mut guild = nobody_is_elite(level, NamedRanks::default());
    assert_eq!(alerts(&guild.run(0, &[])), Vec::<&Action>::new());
}
