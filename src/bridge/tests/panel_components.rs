use super::auto_links::{directory_knows, uuid_for};
use super::marks::list_long_marks;
use super::members_page::{feed, list_of, listed};
use super::panel::{PANEL, member_press, text};
use super::*;
use crate::bridge::components::{COMPONENTS, component_count};
use crate::bridge::panel_pages::AREAS;

fn id(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

const WAITLIST_CHANNEL: NonZeroU64 = NonZeroU64::new(46).unwrap();

// The Discord server has an icon, which the overview shows in a thumbnail.
fn with_icon(core: &mut Core, now: Instant) {
    core.handle(
        bot_access(BotAccess {
            icon: Some("https://cdn.discordapp.com/icons/40/a.png".into()),
            ..BotAccess::default()
        }),
        now,
    );
}

// Each page that the member opens with /config, and a page's own views behind a control, with
// the panel that each draws.
fn drawn(core: &mut Core, now: Instant, roles: &[u64], manager: bool) -> Vec<(String, Panel)> {
    let mut seen = Vec::new();
    let mut keep = |name: String, actions: Vec<Action>| {
        if let Some(Action::PanelRespond {
            response: PanelResponse::Open(panel) | PanelResponse::Update(panel),
            ..
        }) = actions.first()
        {
            seen.push((name, panel.clone()));
        }
    };
    for area in AREAS {
        let name = area.page().name;
        let actions = core.handle(
            member_press(&format!("open:{name}"), &[], roles, manager, "t1"),
            now,
        );
        let asks = questions(&actions);
        keep(name.into(), actions);
        // A pressed Reset to defaults or Move to another server asks on the page before it acts.
        for (ask, cancel) in asks {
            let asked = core.handle(member_press(&ask, &[], roles, manager, "b1"), now);
            keep(format!("{name} asking {ask}"), asked);
            core.handle(member_press(&cancel, &[], roles, manager, "b2"), now);
        }
    }
    core.handle(
        member_press("open:permissions", &[], roles, manager, "t1"),
        now,
    );
    let picked = core.handle(
        member_press(
            &format!("cfg:{PANEL}:permissions:role"),
            &[&OFFICER_ROLE.to_string()],
            roles,
            manager,
            "b1",
        ),
        now,
    );
    keep("permissions with a role".into(), picked);
    assert!(!seen.is_empty(), "no page opened");
    seen
}

// The buttons on the drawn page that ask a question first, each with the button that cancels it.
fn questions(actions: &[Action]) -> Vec<(String, String)> {
    let Some(Action::PanelRespond {
        response: PanelResponse::Open(panel) | PanelResponse::Update(panel),
        ..
    }) = actions.first()
    else {
        return Vec::new();
    };
    panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Buttons(buttons) => Some(buttons),
            _ => None,
        })
        .flatten()
        .filter_map(|button| {
            let mut parts = button.id.splitn(4, ':');
            let (cfg, panel, verb, argument) =
                (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
            matches!(verb, "reset" | "move").then(|| {
                (
                    button.id.clone(),
                    format!("{cfg}:{panel}:cancel_{verb}:{argument}"),
                )
            })
        })
        .collect()
}

// Discord's limit for the text of a message with layout components.
const TEXT: usize = 4000;

// The pages over Discord's limits, with their components and the characters of their text.
fn over_the_limit(core: &mut Core, now: Instant, roles: &[u64], manager: bool) -> Vec<String> {
    drawn(core, now, roles, manager)
        .into_iter()
        .filter_map(|(name, panel)| {
            let count = component_count(&panel);
            let length = text(&panel).chars().count();
            (count > COMPONENTS || length > TEXT).then(|| format!("{name}: {count}, {length}"))
        })
        .collect()
}

#[test]
fn a_fresh_install_draws_every_page_within_discords_limits() {
    let mut core = core_from(Settings::default());
    let now = Instant::now();
    list_long_marks(&mut core, now);
    with_icon(&mut core, now);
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
    let mut rank_roles: Vec<(Rank, NonZeroU64)> = RANKS
        .iter()
        .zip(300..)
        .map(|(rank, role)| (Rank::from(*rank), id(role)))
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
        .with_waitlist_channel(Some(WAITLIST_CHANNEL))
        .with_auto_accept(true)
        .with_welcome(true)
        .with_auto_ranks(true)
        .with_coleweight(true)
        .with_coleweight_leaderboards(true)
        .with_protected_ranks(vec!["Officer".into(), "Elite".into()])
        .with_last_seen_days(Some(30))
        .with_min_experience(Some(50_000))
        .with_new_member_days(Some(7));
    let players: Vec<String> = (1..=12).map(|n| format!("Player{n}")).collect();
    // Outside the guild, so that no member list kicks them.
    let banned: Vec<String> = (1..=12).map(|n| format!("Banned{n}")).collect();
    let names: Vec<&str> = players.iter().chain(&banned).map(String::as_str).collect();
    let kept = Kept {
        bans: banned
            .iter()
            .map(|name| Ban {
                uuid: uuid_for(name),
                reason: "griefing".into(),
                officer: id(8),
                at: wall(0),
                until: None,
                left_to_officer: false,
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
                turned_off: Vec::new(),
                rank_ceiling: Some("Elite".into()),
            })
            .collect(),
        rank_rules: RANKS[1..]
            .iter()
            .map(|rank| RankRule {
                rank: Rank::from(*rank),
                experience: Some(100_000),
                days: Some(30),
                level: Some(200),
                global_place: Some(5_000),
            })
            .collect(),
        bridge_server: Some(SERVER),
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
fn a_configured_bridge_draws_every_page_within_discords_limits() {
    let (mut core, now) = settled_core_with(configured());
    list_long_marks(&mut core, now);
    read_many_ranks(&mut core, now);
    with_icon(&mut core, now);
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

// At 1080p, Discord shows a page of about 6 setting fields in one screen. A role or channel menu
// opens its list below itself, and a scroll closes the list, so a page with one stays shorter.
const FIELDS: usize = 6;
const FIELDS_WITH_MENU: usize = 5;

// The settings that a page draws a control for: a menu, a toggle, a form button, or a rank's
// role menu, which all belong to the rank roles.
fn fields(panel: &Panel) -> (usize, bool) {
    let mut ids: Vec<&str> = Vec::new();
    let mut menu = false;
    for block in &panel.blocks {
        match block {
            Block::Select(Select::Roles { id, .. } | Select::Channel { id, .. }) => {
                menu = true;
                ids.push(id);
            }
            Block::Select(Select::Choice { id, .. }) => ids.push(id),
            Block::Buttons(buttons) => ids.extend(buttons.iter().map(|button| button.id.as_str())),
            _ => {}
        }
    }
    let mut settings: Vec<&str> = ids
        .into_iter()
        .filter_map(|id| {
            let mut parts = id.splitn(4, ':').skip(2);
            match (parts.next()?, parts.next()?) {
                ("set" | "toggle" | "form", key) => Some(key),
                ("rank", _) => Some("discord.rank_roles"),
                _ => None,
            }
        })
        .collect();
    settings.sort_unstable();
    settings.dedup();
    (settings.len(), menu)
}

#[test]
fn every_page_stays_within_its_field_budget() {
    let (mut core, now) = settled_core_with(configured());
    read_many_ranks(&mut core, now);
    let over: Vec<String> = drawn(&mut core, now, &[ADMIN_ROLE], false)
        .into_iter()
        .filter_map(|(name, panel)| {
            let (count, menu) = fields(&panel);
            let budget = if menu { FIELDS_WITH_MENU } else { FIELDS };
            (count > budget).then(|| format!("{name}: {count} of {budget}"))
        })
        .collect();
    assert_eq!(over, Vec::<String>::new());
}

// Whether the control changes a setting from the table.
fn changes_a_setting(id: &str) -> bool {
    matches!(id.split(':').nth(2), Some("set" | "toggle" | "form"))
}

// A setting's control is a section with the setting's name and a line, or sits under a text that
// says what the setting, or its group, does.
#[test]
fn every_setting_on_every_page_has_a_line_that_says_what_it_does() {
    let (mut core, now) = settled_core_with(configured());
    read_many_ranks(&mut core, now);
    core.handle(
        super::feature_permissions::channels(&[(GUILD_CHANNEL.get(), true)]),
        now,
    );
    let mut bare = Vec::new();
    for (name, panel) in drawn(&mut core, now, &[ADMIN_ROLE], false) {
        let mut above = "";
        for block in &panel.blocks {
            let (ids, explained): (Vec<&str>, bool) = match block {
                Block::Section { text, button } => (vec![&button.id], text.contains('\n')),
                Block::Buttons(buttons) => (
                    buttons.iter().map(|button| button.id.as_str()).collect(),
                    above.contains('\n'),
                ),
                Block::Select(Select::Roles { id, .. } | Select::Channel { id, .. })
                | Block::Select(Select::Choice { id, .. }) => (vec![id], above.contains('\n')),
                _ => (Vec::new(), true),
            };
            let unexplained = ids.into_iter().filter(|id| changes_a_setting(id));
            bare.extend(
                unexplained
                    .filter(|_| !explained)
                    .map(|id| format!("{name}: {id}")),
            );
            above = match block {
                Block::Text(text) => text,
                _ => "",
            };
        }
    }
    assert_eq!(bare, Vec::<String>::new());
}

#[test]
fn a_control_that_does_not_fit_its_setting_says_to_open_the_panel_again() {
    let (mut core, now) = settled_core();
    super::panel::open(&mut core, now);
    let pressed = core.handle(
        super::panel::panel_press("toggle:discord.guild_channel", &[], "b1"),
        now,
    );
    assert_eq!(
        super::joining_page::private_text(&pressed),
        "That control can't change this setting. Run /config again for a new panel."
    );
}

// Discord takes at most 25 choices for an option, and /config offers each page but the overview.
#[test]
fn every_page_fits_in_the_area_choices_of_config() {
    assert!(AREAS.len() - 1 <= 25, "{} pages", AREAS.len());
}

// Each Discord feature lacks its permission, and Hypixel refused the bridge account Invite
// members, while the waitlist works and has a queue longer than the page.
#[test]
fn a_bridge_with_disabled_features_draws_every_page_within_discords_limits() {
    let (settings, mut kept) = configured();
    let settings = settings
        .with_chat_look(ChatLook::AsPlayer)
        .with_notification_channel(Some(OTHER_CHANNEL))
        .with_waitlist_channel(None);
    kept.links = vec![super::auto_links::link(8, "Steve")];
    let (mut core, now) = settled_core_with((settings, kept));
    list_long_marks(&mut core, now);
    read_many_ranks(&mut core, now);
    // A closed waitlist lets auto-accept take the request.
    let asked = super::auto_accept::steve_requests(&mut core, now);
    sends_over_time(&mut core, asked, now);
    let now = now + Duration::from_secs(5);
    core.handle(line(super::auto_accept::NO_INVITES), now);
    let closed = [GUILD_CHANNEL, OFFICER_CHANNEL, OTHER_CHANNEL, LOG_CHANNEL];
    core.handle(
        bot_access(BotAccess {
            icon: Some("https://cdn.discordapp.com/icons/40/a.png".into()),
            channels: closed
                .iter()
                .map(|&channel| (channel, false))
                .chain([(WAITLIST_CHANNEL, true)])
                .collect(),
            channel_permissions: closed
                .iter()
                .map(|&channel| ((channel, ChannelPermission::ManageWebhooks), false))
                .collect(),
            ..BotAccess::default()
        }),
        now,
    );
    core.handle(
        member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(
        super::panel::panel_press("set:joining.waitlist_channel", &["46"], "b1"),
        now,
    );
    let joining = super::feature_permissions::page(&mut core, "joining", now);
    assert!(
        joining.contains("**Auto-accept is off** until")
            && joining.contains("**Waitlist is off** until")
            && joining.contains("### Waitlist"),
        "{joining}"
    );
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
