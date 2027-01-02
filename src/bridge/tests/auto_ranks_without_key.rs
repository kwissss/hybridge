// Automatic ranks need a Hypixel key, and either key counts.
use super::auto_rank_runs::{logged_in, logged_in_with, on};
use super::auto_ranks::rule;
use super::coleweight_ranks::{member_elite_officer, promotions, with_coleweight};
use super::feature_permissions::{channels, page};
use super::game_lines::GUILD_MASTER;
use super::joining_page::private_text;
use super::members_page::fetches;
use super::next_ranks::{answer_card, asked, member_start, start};
use super::panel::{member_press, panel_of, panel_press, text};
use super::purge::buttons;
use super::rank_graces::Read::Place;
use super::rank_graces::{
    DAY, Guild, WEEK_LATER, carl_at, carls_grace, demoting, graces, list_with, none, written,
};
use super::restarts::Folder;
use super::setting_entries::audits;
use super::*;
use crate::store::Store;

const OFF: &str = "⚠️ **Automatic ranks are off** until a Hypixel key is set.";

// Alex, Bob, and Carl meet the days of Elite.
fn days() -> Vec<RankRule> {
    vec![member_start(), rule("Elite", None, Some(200), None)]
}

fn with_keys(
    (settings, kept): (Settings, Kept),
    application: bool,
    guild: bool,
) -> (Settings, Kept) {
    let settings = settings.with_lookups(application).with_guild_key(guild);
    (settings, kept)
}

fn without_key(start: (Settings, Kept)) -> (Settings, Kept) {
    with_keys(start, false, false)
}

fn run_starts(actions: &[Action]) -> bool {
    (actions.iter()).any(|action| matches!(action, Action::Save(Part::LastRankRun(None))))
}

#[test]
fn without_a_key_the_daily_run_does_not_start_and_the_panel_says_why() {
    let (mut core, now, mut actions) = logged_in(without_key(on(days())));
    for hour in 0..=48 {
        let at = now + Duration::from_secs(hour * 3_600);
        actions.extend(core.handle(Event::Tick, at));
    }
    assert!(!run_starts(&actions), "{actions:?}");
    let later = now + DAY * 2;
    let shown = page(&mut core, "auto_ranks", later);
    assert_eq!(shown.matches(&format!("> {OFF}")).count(), 1, "{shown}");
    assert!(!shown.contains("Change ranks"), "{shown}");
    let overview = page(&mut core, "overview", later);
    assert!(overview.contains(&format!("↳ {OFF}")), "{overview}");
    core.handle(channels(&[(LOG_CHANNEL.get(), false)]), later);
    let granted = core.handle(channels(&[(LOG_CHANNEL.get(), true)]), later);
    let status = (granted.iter()).find_map(|action| match action {
        Action::Alert {
            kind: AlertKind::BridgeStatus,
            card,
            ..
        } => Some(card.sections.join("\n")),
        _ => None,
    });
    let status = status.expect("a status card");
    assert!(status.contains(&format!("↳ {OFF}")), "{status}");
}

#[test]
fn either_key_alone_is_enough_and_a_rejected_key_disables_nothing() {
    for (application, guild, check, label) in [
        (true, false, Fetch::KeyCheck, "API key"),
        (false, true, Fetch::GuildKeyCheck, "Guild key"),
    ] {
        // The next run starts a day after the login.
        let (mut core, now, _) = logged_in(with_keys(start(days()), application, guild));
        core.handle(Event::CheckKey, now);
        let invalid = r#"{"success":false,"cause":"Invalid API key"}"#;
        core.handle(fetched_with_limit(check, 403, invalid, None), now);
        let overview = page(&mut core, "overview", now);
        let rejected = format!("{label}: rejected by Hypixel");
        assert!(overview.contains(&rejected), "{overview}");
        assert!(!overview.contains("are off**"), "{overview}");
        assert!(run_starts(&core.handle(Event::Tick, now + DAY)), "{label}");
    }
}

fn typed(command: &str) -> Event {
    line(&format!("Guild > [MVP+] Alex [Member]: {command}"))
}

// Alex meets the days of Elite, and has no link.
#[test]
fn nextrank_without_a_key_says_what_is_missing_and_promotes_nobody() {
    let text = "Automatic ranks need a Hypixel key. The person who hosts the bridge can set one.";
    for command in ["!nextrank", "!nextrank Alex", "!nextrank Nobody"] {
        let (mut core, now, _) = logged_in(without_key(start(days())));
        let asked = core.handle(typed(command), now);
        assert_eq!(fetches(&asked), Vec::<&Fetch>::new(), "{command}");
        assert_eq!(sends_over_time(&mut core, asked, now), [gc(text)]);
    }
    for player in ["", "Alex"] {
        let (mut core, now, _) = logged_in(without_key(start(days())));
        let mut actions = core.handle(asked(player), now);
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(5)));
        assert_eq!(promotions(&actions), Vec::<&str>::new());
        assert_eq!(answer_card(actions), refused_card(text));
    }
}

#[test]
fn nextrank_without_a_key_says_that_officers_give_the_ranks_while_automatic_ranks_are_off() {
    let (settings, kept) = without_key(start(days()));
    let (mut core, now, _) = logged_in((settings.with_auto_ranks(false), kept));
    let asked = core.handle(typed("!nextrank Alex"), now);
    let text = "Officers give the ranks in this guild.";
    assert_eq!(sends_over_time(&mut core, asked, now), [gc(text)]);
}

const SET_ONE: &str = "Automatic ranks need a Hypixel key. Set one on the host.";

fn open_page(core: &mut Core, now: Instant) -> Panel {
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    panel_of(&core.handle(open, now)).clone()
}

#[test]
fn the_page_without_a_key_shows_the_rules_and_refuses_each_change_of_them() {
    let (mut core, now, _) = logged_in(without_key(start(days())));
    let shown = open_page(&mut core, now);
    let ladder =
        format!("### Ladder\n{SET_ONE}\n**Member** · Start\n**Elite** · 200 days in the guild");
    assert!(text(&shown).ends_with(&ladder), "{}", text(&shown));
    let labels: Vec<&str> = buttons(&shown).iter().map(|(label, ..)| *label).collect();
    assert_eq!(labels, ["On", "Off", "Back", "Reset to defaults"]);
    let menus = (shown.blocks.iter()).filter(|block| matches!(block, Block::Select(_)));
    assert_eq!(menus.count(), 0);
    for (control, values) in [
        ("choose:Officer", &[][..]),
        ("edit", &["Elite"]),
        ("conditions:Elite", &["off", "300", "off", "off"]),
        ("save", &[]),
        ("confirm", &[]),
    ] {
        let control = format!("auto_ranks:{control}");
        let pressed = core.handle(panel_press(&control, values, "b1"), now);
        assert_eq!(private_text(&pressed), SET_ONE, "{control}");
    }
    assert_eq!(text(&open_page(&mut core, now)), text(&shown));
}

// The last list names no Elite, so its place is not known, and only !nextrank gives a level.
#[test]
fn the_page_without_a_key_does_not_say_that_promotions_wait_or_who_asks_for_a_rank() {
    let page = |start| {
        let list = list_with("Officer", "Member");
        let (mut core, now, _) = logged_in_with(start, &GUILD_MASTER, list);
        text(&open_page(&mut core, now))
    };
    let rules = || {
        let captain = rule("Captain", None, None, Some(200));
        days().into_iter().chain([captain]).collect()
    };
    let shown = page(without_key(start(rules())));
    assert!(shown.contains("**Elite** · 200 days"), "{shown}");
    assert!(!shown.contains("wait"), "{shown}");
    assert!(!shown.contains("nextrank"), "{shown}");
    assert!(page(start(rules())).contains("nextrank"));
}

const SWITCH: &str = "toggle:auto_ranks.demote_lost_place";

#[test]
fn without_a_key_the_switch_for_demotions_opens_no_preview_and_stays_off() {
    let with_places = without_key(with_coleweight(start(member_elite_officer())));
    let (mut core, now, _) = logged_in(with_places);
    let before = text(&open_page(&mut core, now));
    assert!(before.contains("Demote for a lost place"), "{before}");
    let mut all = Vec::new();
    for control in [SWITCH, "auto_ranks:confirm"] {
        let pressed = core.handle(panel_press(control, &[], "b1"), now);
        assert_eq!(private_text(&pressed), SET_ONE, "{control}");
    }
    for second in 1..=10 {
        all.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
    }
    assert_eq!(coleweight::asked(&all), []);
    let after = open_page(&mut core, now + Duration::from_secs(10));
    assert_eq!(text(&after), before);
    assert_eq!(buttons(&after)[1].0, "Off");
}

#[test]
fn without_a_key_the_switch_for_demotions_still_turns_off() {
    let (settings, kept) = without_key(with_coleweight(start(member_elite_officer())));
    let (mut core, now, _) = logged_in((settings.with_demote_lost_place(true), kept));
    open_page(&mut core, now);
    let pressed = core.handle(panel_press(SWITCH, &[], "b1"), now);
    assert_eq!(
        audits(&pressed),
        [
            "Demotions for a lost place · Members › Automatic ranks\n**Before** · on\n**After** · off"
        ]
    );
}

fn save_all(store: &Store, actions: &[Action], at: SystemTime) {
    for action in actions {
        if let Action::Save(part) = action {
            store.save(part, at).unwrap();
        }
    }
}

// Carl lost his place on day 0. The bridge runs without a key from day 1 to day 10, and with one
// again after that.
#[test]
fn the_rules_and_a_grace_period_survive_a_start_without_a_key() {
    let folder = Folder::new("ranks-without-key");
    let store = Store::open(&folder.0.join("hybridge.db")).unwrap();
    let rules = Part::RankRules(member_elite_officer());
    store.save(&rules, wall(0)).unwrap();
    let day = |day: u64| wall(day * 86_400);
    // The members come from the test, and what automatic ranks keep comes from the store.
    let started = |lookups: bool, from: u64| {
        let (settings, members) = demoting(vec![]);
        let stored = store.kept(day(from)).unwrap();
        let kept = Kept {
            rank_rules: stored.rank_rules,
            last_rank_run: stored.last_rank_run,
            ranks_adopted: stored.ranks_adopted,
            given_ranks: stored.given_ranks,
            grace_periods: stored.grace_periods,
            ..members
        };
        let settings = settings.with_lookups(lookups).with_wall_start(day(from));
        Guild::with((settings, kept), "Officer", "Elite")
    };
    let carl_falls = carl_at(Place(5_431));

    let mut guild = started(true, 0);
    let ran = guild.run(0, &carl_falls);
    let grace = carls_grace(WEEK_LATER, None);
    assert_eq!(graces(&ran), written(grace.clone()));
    save_all(&store, &ran, day(0));

    let mut guild = started(false, 1);
    let mut idle = guild.started();
    for hour in 0..=9 * 24 {
        let at = guild.now + Duration::from_secs(hour * 3_600);
        idle.extend(guild.core.handle(Event::Tick, at));
    }
    assert!(!run_starts(&idle), "{idle:?}");
    save_all(&store, &idle, day(10));
    let kept = store.kept(day(10)).unwrap();
    assert_eq!(kept.rank_rules, member_elite_officer());
    assert_eq!(kept.grace_periods, [grace]);

    let ran = started(true, 10).run(0, &carl_falls);
    assert_eq!(promotions(&ran), ["Carl Member"]);
    assert_eq!(graces(&ran), none());
}
