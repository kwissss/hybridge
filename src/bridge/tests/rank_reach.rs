use super::auto_rank_runs::{logged_in, on, read_list};
use super::auto_ranks::{members, opened_with, preview, rule};
use super::joining_page::private_text;
use super::member_list::read_list as read_member_list;
use super::members_page::{list_of, listed};
use super::panel::{open, panel_of, panel_press, text};
use super::purge::{admin_opens, review, stay};
use super::rank_limits::slash_as;
use super::rank_picker::{rank_buttons, ranks_read_from};
use super::suggestions::{suggestions, typing};
use super::*;

const UNKNOWN: &str = "The bridge account's guild rank is not known yet.";

// Steve is the Guild Master, Carl is Elite, and Alex and Bob are members. With its rank
// known, the bridge account is Staff, so it reaches Elite and Member.
fn guild_list(rank_known: bool) -> Vec<Event> {
    let mut rows = vec![
        line("                             -- Guild Master --"),
        listed("[VIP] Steve ●  ", &[false]),
    ];
    if rank_known {
        rows.extend([
            line("                             -- Staff --"),
            listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        ]);
    }
    rows.extend([
        line("                             -- Elite --"),
        listed("[MVP] Carl ●  ", &[false]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  ", &[false, false]),
    ]);
    list_of(rows)
}

fn guild_members() -> Kept {
    members(vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ])
}

fn picker(list: Vec<Event>) -> Vec<String> {
    let (mut core, now) = ranks_read_from(settings(), list);
    let page = core.handle(panel_press("area:auto_ranks", &[], "b1"), now);
    rank_buttons(panel_of(&page), ":choose:")
        .into_iter()
        .map(|(rank, _)| rank.to_string())
        .collect()
}

// The rows of the purge list, or its refusal.
fn purge(list: Vec<Event>) -> Vec<String> {
    let (mut core, now) = ready_core_with((stay(Some(30), None), guild_members()));
    admin_opens(&mut core, now);
    let later = read_member_list(&mut core, list, now);
    core.handle(panel_press("area:purge", &[], "b0"), later);
    let pressed = core.handle(panel_press("purge:review", &[], "b1"), later);
    if !matches!(pressed.first(), Some(Action::PanelRespond { .. })) {
        return vec![private_text(&pressed)];
    }
    review(&mut core, later)
        .lines()
        .filter(|row| row.contains(" · seen "))
        .map(String::from)
        .collect()
}

fn suggestion(list: Vec<Event>) -> Vec<String> {
    let (mut core, now) = ready_core();
    let later = read_member_list(&mut core, list, now);
    suggestions(core.handle(typing("invite", "rank", ""), later)).concat()
}

// The game line of an admin's /promote, or its refusal.
fn officer_action(list: Vec<Event>) -> Vec<String> {
    let (mut core, now) = ready_core_with(guild_members());
    let later = read_member_list(&mut core, list, now);
    let actions = core.handle(slash_as("promote", &["Alex"], &[ADMIN_ROLE]), later);
    if let [Action::Respond { .. }, Action::Audit { .. }] = actions.as_slice() {
        return vec![private_text(&actions[..1]).replace("❌\u{2002}", "")];
    }
    in_game(sends_over_time(&mut core, actions, later))
}

fn run(list: Vec<Event>) -> Vec<String> {
    let (mut core, now, started) = logged_in(on(guild_members().rank_rules));
    let (later, listed) = read_list(&mut core, started, now, list);
    in_game(sends_over_time(&mut core, listed, later))
}

// The preview's count and its promotions.
fn preview_rows(list: Vec<Event>) -> Vec<String> {
    let (mut core, now, _) = opened_with((settings(), guild_members()), list);
    preview(&mut core, now)
        .lines()
        .skip_while(|line| *line != "### Preview")
        .filter(|line| line.starts_with("**") || line.contains(" → "))
        .map(String::from)
        .collect()
}

fn in_game(actions: Vec<Action>) -> Vec<String> {
    actions
        .into_iter()
        .filter_map(|action| match action {
            Action::SendInGame(line) => Some(line),
            _ => None,
        })
        .collect()
}

type Reader = fn(Vec<Event>) -> Vec<String>;

#[test]
fn every_reader_keeps_to_the_bridge_accounts_reach_and_reaches_nobody_while_its_rank_is_unknown() {
    let cases: [(&str, Reader, &[&str], &[&str]); 6] = [
        ("rank picker", picker, &["Elite", "Member"], &[]),
        (
            "purge",
            purge,
            &[
                "Alex · Member · seen <t:1690000000:R>",
                "Bob · Member · seen <t:1690000000:R>",
                "Carl · Elite · seen <t:1690000000:R>",
            ],
            &[UNKNOWN],
        ),
        ("suggestion", suggestion, &["Elite", "Member"], &[]),
        (
            "officer action",
            officer_action,
            &["g promote a1e0a1e0a1e0a1e0a1e0a1e0a1e0a1e0"],
            &[UNKNOWN],
        ),
        (
            "run",
            run,
            &[
                "g setrank a1e0a1e0a1e0a1e0a1e0a1e0a1e0a1e0 Elite",
                "g setrank b0bb0bb0bb0bb0bb0bb0bb0bb0bb0bb0 Elite",
            ],
            &[],
        ),
        (
            "preview",
            preview_rows,
            &[
                "**2 members would move up now.** Check the list, then confirm.",
                "Alex · Member → Elite",
                "Bob · Member → Elite",
            ],
            &["**Nobody would move up now.**"],
        ),
    ];
    for (reader, read, known, unknown) in cases {
        assert_eq!(
            read(guild_list(true)),
            known,
            "{reader} with the rank known"
        );
        assert_eq!(
            read(guild_list(false)),
            unknown,
            "{reader} with the rank unknown"
        );
    }
}

// The bridge account is Staff, so Carl, who has the days in the guild for Staff, stays Elite.
#[test]
fn a_ladder_rank_not_below_the_bridge_account_gets_no_promotion_and_shows_a_problem() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
        rule("Staff", None, Some(200), None),
    ];
    let problem =
        "⚠️ **Nobody can move up to Staff** because it is not below the bridge account's rank.";
    let (mut core, now, started) = logged_in(on(rules.clone()));
    let (later, listed) = read_list(&mut core, started, now, guild_list(true));
    assert_eq!(
        in_game(sends_over_time(&mut core, listed, later)),
        [
            format!("g setrank {ALEX} Elite"),
            format!("g setrank {BOB} Elite")
        ]
    );
    let overview = text(&open(&mut core, later));
    assert!(overview.contains(&format!("↳ {problem}")), "{overview}");
    let (mut core, now, _) = opened_with((settings(), members(rules)), guild_list(true));
    let page = text(panel_of(
        &core.handle(panel_press("area:auto_ranks", &[], "b1"), now),
    ));
    assert!(page.contains(&format!("> {problem}")), "{page}");
}

// The bridge account is Staff, so it reaches Elite and not Staff.
#[test]
fn the_automatic_ranks_page_is_yellow_while_its_ladder_has_a_rank_out_of_reach() {
    let elite = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ];
    let staff = [elite.clone(), vec![rule("Staff", None, Some(200), None)]].concat();
    let color = |core: &mut Core, control: &str, now| {
        panel_of(&core.handle(panel_press(control, &[], "b1"), now)).color
    };
    let (mut core, now, _) = opened_with((settings(), members(elite)), guild_list(true));
    assert_eq!(color(&mut core, "area:auto_ranks", now), BLURPLE);
    let (mut core, now, _) = opened_with((settings(), members(staff)), guild_list(true));
    assert_eq!(color(&mut core, "area:auto_ranks", now), YELLOW);
    // The draft drops Staff while the saved rules keep it.
    assert_eq!(color(&mut core, "auto_ranks:choose:Staff", now), BLURPLE);
}
