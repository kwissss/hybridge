use super::auto_ranks::{members, opened, opened_with, rule};
use super::members_page::{BRIDGE_ACCOUNT, HYPIXEL_GUILD, feed, list_of, listed};
use super::panel::{input, panel_of, text};
use super::purge::buttons;
use super::*;

const READING: &str = "-# Reading the guild's ranks from its member list…";

// The panel as the last answer or edit among the actions drew it.
fn last_panel(actions: &[Action]) -> &Panel {
    actions
        .iter()
        .rev()
        .find_map(|action| match action {
            Action::EditPanel { panel, .. }
            | Action::PanelRespond {
                response: PanelResponse::Open(panel) | PanelResponse::Update(panel),
                ..
            } => Some(panel),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no panel: {actions:?}"))
}

// The ladder says why no rank can be added, and only the Automatic ranks switch and Back stay.
fn assert_closed(panel: &Panel, ladder: &str) {
    let shown = text(panel);
    assert!(shown.contains(&format!("### Ladder\n{ladder}")), "{shown}");
    let labels: Vec<&str> = buttons(panel).iter().map(|(label, ..)| *label).collect();
    assert_eq!(labels, ["Off", "Back"], "{shown}");
    assert!(
        !panel
            .blocks
            .iter()
            .any(|block| matches!(block, Block::Select(_))),
        "{shown}"
    );
}

fn admin_opens(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(
        input("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    )
}

// After the list, the redraw that is due comes on the next tick.
fn after_list(core: &mut Core, listed: Vec<Action>, now: Instant) -> Vec<Action> {
    let mut actions = listed;
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(3)));
    actions
}

// The guild data of `opened_with` lists no rank either.
#[test]
fn a_guild_with_only_the_guild_master_has_no_ranks_to_climb() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
    ]);
    let (mut core, now, listed) = opened_with((settings(), Kept::default()), list);
    let actions = after_list(&mut core, listed, now);
    assert_closed(
        last_panel(&actions),
        "The guild has no ranks to climb yet. Add ranks in the game, then open this page again.",
    );
}

// Without a key, only the member list names ranks, and it names only the ranks that members hold.
#[test]
fn without_a_key_the_ladder_does_not_claim_that_the_guild_has_no_ranks() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
    ]);
    let start = (settings().with_lookups(false), Kept::default());
    let (mut core, now, listed) = opened_with(start, list);
    let actions = after_list(&mut core, listed, now);
    assert_closed(
        last_panel(&actions),
        "No member holds a rank to climb yet. Ranks that nobody holds show here with a Hypixel API key, or once a member holds one.",
    );
}

#[test]
fn a_bridge_account_on_the_lowest_rank_can_move_nobody_up() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP] Steve ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
    ]);
    let (mut core, now, listed) = opened_with((settings(), Kept::default()), list);
    let actions = after_list(&mut core, listed, now);
    assert_closed(
        last_panel(&actions),
        "Nobody can move up, because no rank is below the bridge account's rank.",
    );
}

#[test]
fn a_member_list_without_the_bridge_account_leaves_its_rank_unknown() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP] Steve ●  ", &[true]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  ", &[true]),
    ]);
    let (mut core, now, listed) = opened_with((settings(), Kept::default()), list);
    let actions = after_list(&mut core, listed, now);
    assert_closed(
        last_panel(&actions),
        "The bridge account's guild rank is not known yet.",
    );
}

#[test]
fn the_ladder_waits_for_the_member_list_and_says_so_when_it_fails() {
    let (mut core, now) = ready_core();
    let opened = admin_opens(&mut core, now);
    assert_closed(panel_of(&opened), READING);
    let sent = sends_over_time(&mut core, opened, now);
    assert!(sent.contains(&Action::SendInGame("g members".into())));
    let failed = core.handle(Event::Tick, now + Duration::from_secs(20));
    assert_closed(
        last_panel(&failed),
        "Hypixel didn't send the guild's ranks. Open the page again.",
    );
}

#[test]
fn while_offline_the_ladder_waits_for_the_connection() {
    let (mut core, now) = ready_core();
    core.handle(Event::Disconnected(Side::Minecraft), now);
    assert_closed(
        panel_of(&admin_opens(&mut core, now)),
        "-# The guild's ranks show once the bridge connects to Hypixel.",
    );
}

// The member list of the old guild stays after the account leaves it.
#[test]
fn outside_a_guild_the_ladder_offers_no_rank_but_still_shows_the_rules() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(1), None, None),
    ];
    let (mut core, now, _) = opened((settings(), members(rules)));
    let later = now + Duration::from_secs(3);
    let left = core.handle(line("You must be in a guild to use this command!"), later);
    let panel = last_panel(&left);
    assert_closed(
        panel,
        "The bridge account isn't in a guild. The guild's ranks show here once it joins one.\n\
         **Member** · Start\n\
         **Elite** · 1 guild experience in 7 days",
    );
}

// The member list names only the ranks that members hold, and the guild data names them all.
#[test]
fn the_ladder_offers_the_ranks_that_nobody_holds_from_the_guild_data() {
    let (mut core, now) = ready_core();
    let opened = admin_opens(&mut core, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let mut actions = feed(
        &mut core,
        list_of(vec![
            line("                             -- Guild Master --"),
            listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        ]),
        later,
    );
    actions.extend(core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later));
    let actions = after_list(&mut core, actions, later);
    let panel = last_panel(&actions);
    let shown = text(panel);
    assert!(
        shown.contains("### Ladder\nPress a rank to add it."),
        "{shown}"
    );
    let labels: Vec<&str> = buttons(panel).iter().map(|(label, ..)| *label).collect();
    assert_eq!(
        labels,
        ["Off", "Officer", "Member", "Save", "Back"],
        "{shown}"
    );
}

// The guild data may be older than a rank that the member list names.
#[test]
fn a_rank_that_only_the_member_list_names_stays_on_the_ladder() {
    let (mut core, now) = ready_core();
    let opened = admin_opens(&mut core, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let mut actions = feed(
        &mut core,
        list_of(vec![
            line("                             -- Guild Master --"),
            listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
            line("                             -- officer --"),
            listed("[VIP] Steve ●  ", &[false]),
            line("                             -- Elite --"),
            listed("[MVP] Carl ●  ", &[false]),
        ]),
        later,
    );
    actions.extend(core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later));
    let actions = after_list(&mut core, actions, later);
    let panel = last_panel(&actions);
    let labels: Vec<&str> = buttons(panel).iter().map(|(label, ..)| *label).collect();
    assert_eq!(
        labels,
        ["Off", "officer", "Elite", "Member", "Save", "Back"],
        "{}",
        text(panel)
    );
}
