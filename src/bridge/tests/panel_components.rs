use super::auto_links::{directory_knows, uuid_for};
use super::members_page::{feed, list_of, listed};
use super::panel::{PANEL, input};
use super::*;
use crate::bridge::auto_ranks::RankRule;
use crate::bridge::components::{COMPONENTS, component_count};
use crate::bridge::panel_pages::AREAS;

fn id(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

// The bot has an avatar, which the overview shows in a thumbnail.
fn with_avatar(core: &mut Core, now: Instant) {
    core.handle(
        Event::BotAccess(BotAccess {
            avatar: Some("https://cdn.discordapp.com/avatars/1/a.png".into()),
            ..BotAccess::default()
        }),
        now,
    );
}

// Each page that the member opens with /config, and a page's own views behind a control, with
// the components of each that are over Discord's limit.
fn over_the_limit(core: &mut Core, now: Instant, roles: &[u64], manager: bool) -> Vec<String> {
    let mut seen = Vec::new();
    let mut over = Vec::new();
    let mut count = |name: String, actions: Vec<Action>| {
        if let Some(Action::PanelRespond {
            response: PanelResponse::Open(panel) | PanelResponse::Update(panel),
            ..
        }) = actions.first()
        {
            let count = component_count(panel);
            if count > COMPONENTS {
                over.push(format!("{name}: {count}"));
            }
            seen.push(name);
        }
    };
    for area in AREAS {
        let name = area.page().name;
        let actions = core.handle(
            input(&format!("open:{name}"), &[], roles, manager, "t1"),
            now,
        );
        count(name.into(), actions);
    }
    core.handle(input("open:permissions", &[], roles, manager, "t1"), now);
    let picked = core.handle(
        input(
            &format!("cfg:{PANEL}:permissions:role"),
            &[&OFFICER_ROLE.to_string()],
            roles,
            manager,
            "b1",
        ),
        now,
    );
    count("permissions with a role".into(), picked);
    assert!(!seen.is_empty(), "no page opened");
    over
}

#[test]
fn a_fresh_install_draws_every_page_within_discords_component_limit() {
    let mut core = core_from(Settings::default());
    let now = Instant::now();
    with_avatar(&mut core, now);
    assert_eq!(
        over_the_limit(&mut core, now, &[], true),
        Vec::<String>::new()
    );
}

const RANKS: [&str; 6] = [
    "Guild Master",
    "Officer",
    "Elite",
    "Veteran",
    "Member",
    "Recruit",
];

// Every channel and role is set, the guild has a Guild Master and five more ranks, and every
// list that a page shows is longer than the page.
fn configured() -> (Settings, Kept) {
    let roles = |from: u64| (from..from + 25).map(id).collect::<Vec<_>>();
    let mut rank_roles: Vec<(String, NonZeroU64)> = RANKS
        .iter()
        .zip(300..)
        .map(|(rank, role)| (rank.to_string(), id(role)))
        .collect();
    rank_roles.push(("Former".into(), id(399)));
    let settings = settings()
        .with_officer_roles([vec![id(OFFICER_ROLE)], roles(100)].concat())
        .with_admin_roles([vec![id(ADMIN_ROLE)], roles(200)].concat())
        .with_verified_role(Some(id(30)))
        .with_guild_member_roles(roles(400))
        .with_join_roles(roles(500))
        .with_rank_roles(rank_roles)
        .with_sync_nicknames(true)
        .with_auto_link(true)
        .with_waitlist_channel(Some(id(46)))
        .with_auto_accept(true)
        .with_welcome(true)
        .with_auto_ranks(true)
        .with_protected_ranks(vec!["Officer".into(), "Elite".into()])
        .with_last_seen_days(Some(30))
        .with_min_experience(Some(50_000))
        .with_new_member_days(Some(7));
    let players: Vec<String> = (1..=12).map(|n| format!("Player{n}")).collect();
    let names: Vec<&str> = players.iter().map(String::as_str).collect();
    let kept = Kept {
        bans: names
            .iter()
            .map(|name| Ban {
                uuid: uuid_for(name),
                reason: "griefing".into(),
                officer: id(8),
                at: wall(0),
                until: None,
            })
            .collect(),
        player_names: directory_knows(&names),
        waitlist: WaitlistState {
            queue: (1..=12).map(|n| id(600 + n)).collect(),
            ..WaitlistState::default()
        },
        role_permissions: (0..10)
            .map(|n| RolePermissions {
                role: id(OFFICER_ROLE + 1000 * n),
                commands: vec!["kick".into(), "mute".into()],
                rank_ceiling: Some("Elite".into()),
            })
            .collect(),
        rank_rules: RANKS[1..]
            .iter()
            .map(|rank| RankRule {
                rank: rank.to_string(),
                experience: Some(100_000),
                days: Some(30),
                level: Some(200),
            })
            .collect(),
        ..Kept::default()
    };
    (settings, kept)
}

fn read_many_ranks(core: &mut Core, now: Instant) {
    core.handle(slash("list", 9, "t0"), now);
    let mut rows = Vec::new();
    for (index, rank) in RANKS.iter().enumerate() {
        rows.push(line(&format!("                             -- {rank} --")));
        rows.push(listed(&format!("[VIP] Player{} ●  ", index + 1), &[true]));
        rows.push(line(""));
    }
    feed(core, list_of(rows), now);
}

#[test]
fn a_configured_bridge_draws_every_page_within_discords_component_limit() {
    let (mut core, now) = ready_core_with(configured());
    read_many_ranks(&mut core, now);
    with_avatar(&mut core, now);
    assert_eq!(
        over_the_limit(&mut core, now, &[ADMIN_ROLE], false),
        Vec::<String>::new(),
        "admin"
    );
    assert_eq!(
        over_the_limit(&mut core, now, &[OFFICER_ROLE], false),
        Vec::<String>::new(),
        "officer"
    );
}
