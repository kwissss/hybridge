use super::joining_page::private_text;
use super::link_members::{
    Guild, LINKER_ROLE, admin_opens, each_source, guild_core, guild_list, page_core, press,
    server_member,
};
use super::members_page::feed;
use super::panel::{PANEL, linked_pages, member_press, panel_of, rows, text};
use super::player_links::{id, link, uuid_for};
use super::*;

fn card(actions: &[Action]) -> String {
    text(panel_of(actions))
}

fn placeholder(actions: &[Action]) -> String {
    panel_of(actions)
        .blocks
        .iter()
        .find_map(|block| match block {
            Block::Select(Select::Member { placeholder, .. }) => Some(placeholder.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no member menu: {actions:?}"))
}

// Whether the Link button of the card can be pressed.
fn link_enabled(actions: &[Action]) -> bool {
    let Some(Block::Buttons(buttons)) = panel_of(actions).blocks.last() else {
        panic!("{actions:?}");
    };
    let link = buttons
        .iter()
        .find(|button| button.label == "Link")
        .unwrap();
    !link.disabled
}

fn links_made(actions: &[Action]) -> usize {
    actions
        .iter()
        .filter(|action| matches!(action, Action::Audit { .. }))
        .count()
}

#[test]
fn the_review_shows_one_card_for_each_member_and_moves_on_after_link_and_skip() {
    let (mut core, now) = page_core(&each_source());
    let first = press(&mut core, "review", &[], now);
    assert_eq!(
        card(&first),
        "## Link members · 1 of 5\n\
         ### Fern\\_Glade\nRank **Member**\n\
         No suggestion. Pick their Discord member, or skip.\n\
         -# 0 linked · 0 skipped"
    );
    assert_eq!(placeholder(&first), "Pick their Discord member");
    assert_eq!(rows(panel_of(&first)), [vec!["Back", "Skip", "Link"]]);
    assert!(!link_enabled(&first));

    let second = press(&mut core, "skip", &[], now);
    assert_eq!(
        card(&second),
        "## Link members · 2 of 5\n\
         ### Lanternmoth\nRank **Member**\n\
         Suggested: **lantern.moth** · @lantern.moth\n\
         -# Their Hypixel profile names this Discord account.\n\
         -# 0 linked · 1 skipped"
    );
    assert!(link_enabled(&second));

    let third = press(&mut core, "link", &[], now);
    let lanternmoth = uuid_for("Lanternmoth");
    assert_eq!(
        third[1..],
        [
            log_entry(
                "🔗",
                "Account linked",
                GREEN,
                Some(lanternmoth),
                &[
                    ("Player", "Lanternmoth"),
                    ("Member", "<@101>"),
                    ("By", "<@7>")
                ],
                2
            ),
            Action::Save(Part::Links(vec![
                link(109, "OldFern"),
                link(101, "Lanternmoth")
            ])),
            Action::SyncRoles(MemberSync {
                server: Some(SERVER),
                member: id(101),
                add: vec![id(31)],
                remove: Vec::new(),
                nickname: None,
                roles_keeping_name: Vec::new(),
                in_run: false,
                reason: "Lanternmoth is Member in the guild".into(),
            }),
            Action::LogPlayer(player_logs::linked(
                101,
                player_logs::named(lanternmoth, "Lanternmoth")
            )),
        ]
    );
    assert_eq!(
        card(&third),
        "## Link members · 3 of 5\n\
         ### Mossy\nRank **Member**\n\
         Suggested: **Sir Mossy (EU)** · @harbor\\_light\n\
         -# Same name as their Minecraft name. Check that it's them.\n\
         -# 1 linked · 1 skipped"
    );
    assert_eq!(placeholder(&third), "Not right? Pick their Discord member");
}

#[test]
fn a_pick_in_the_member_menu_links_at_once_and_a_linked_pick_is_refused_on_the_card() {
    let (mut core, now) = page_core(&each_source());
    let mossy = uuid_for("Mossy");
    press(&mut core, "pick", &[mossy.as_str()], now);
    let refused = press(&mut core, "member", &["109"], now);
    assert_eq!(links_made(&refused), 0, "{refused:?}");
    assert_eq!(
        card(&refused),
        "## Link members · 3 of 5\n\
         ### Mossy\nRank **Member**\n\
         Suggested: **Sir Mossy (EU)** · @harbor\\_light\n\
         -# Same name as their Minecraft name. Check that it's them.\n\
         <@109> is linked to OldFern already. Pick someone else.\n\
         -# 0 linked · 0 skipped"
    );
    let linked = press(&mut core, "member", &["105"], now);
    assert!(
        linked.contains(&Action::Save(Part::Links(vec![
            link(109, "OldFern"),
            link(105, "Mossy")
        ]))),
        "{linked:?}"
    );
    assert!(card(&linked).contains("· 4 of 5"), "{}", card(&linked));
}

#[test]
fn after_the_last_member_the_summary_counts_the_links_and_skips() {
    let (mut core, now) = page_core(&each_source());
    let quill = uuid_for("Quill");
    press(&mut core, "pick", &[quill.as_str()], now);
    let summary = press(&mut core, "link", &[], now);
    assert_eq!(
        card(&summary),
        "## Link members\n**Linked 1 member.** Skipped 0.\n\
         -# 4 members are still not linked. Review again to pick their Discord accounts."
    );
    assert_eq!(rows(panel_of(&summary)), [vec!["Back", "Review again"]]);
    let again = press(&mut core, "again", &[], now);
    assert!(card(&again).contains("· 1 of 4"), "{}", card(&again));
    let list = press(&mut core, "list", &[], now);
    assert!(
        card(&list).contains("**4 members aren't linked**"),
        "{}",
        card(&list)
    );
}

#[test]
fn the_review_lists_every_candidate_of_a_conflict_and_waits_for_a_pick() {
    let (mut core, now) = page_core(&Guild {
        players: &["Bramble"],
        profiles: &[],
        server: vec![
            server_member(106, "bramble", None, None),
            server_member(107, "brambleberry", Some("Bramble."), None),
        ],
        roles: Vec::new(),
    });
    let first = press(&mut core, "review", &[], now);
    assert_eq!(
        card(&first),
        "## Link members · 1 of 1\n\
         ### Bramble\nRank **Member**\n\
         2 candidates. Pick the right one in the menu.\n\
         **bramble** · @bramble · Same name as their Minecraft name. Check that it's them.\n\
         **Bramble.** · @brambleberry · Same name as their Minecraft name. Check that it's them.\n\
         -# 0 linked · 0 skipped"
    );
    assert!(!link_enabled(&first));
    let linked = press(&mut core, "member", &["107"], now);
    assert_eq!(links_made(&linked), 1, "{linked:?}");
}

#[test]
fn a_link_from_the_page_sends_the_member_nothing() {
    let (mut core, now) = page_core(&each_source());
    press(&mut core, "suggested", &[], now);
    let actions = press(&mut core, "confirm", &[], now);
    assert_eq!(links_made(&actions), 1);
    assert!(
        !actions.iter().any(|action| matches!(
            action,
            Action::DirectMessage { .. } | Action::LinkNotice { .. }
        )),
        "{actions:?}"
    );
    // The member speaks in a bridge channel, which is when a link notice goes out.
    let spoke = core.handle(
        Event::DiscordMessage(Box::new(DiscordMessage {
            user: id(101),
            ..message("hi")
        })),
        now,
    );
    assert!(
        !spoke
            .iter()
            .any(|action| matches!(action, Action::LinkNotice { .. })),
        "{spoke:?}"
    );
}

fn officer_opens(core: &mut Core, area: &str, roles: &[u64], now: Instant) -> Vec<Action> {
    core.handle(
        member_press(&format!("open:{area}"), &[], roles, false, "t1"),
        now,
    )
}

fn linker() -> Vec<RolePermissions> {
    vec![RolePermissions {
        role: id(LINKER_ROLE),
        commands: vec!["forcelink".into()],
        turned_off: Vec::new(),
        rank_ceiling: None,
    }]
}

#[test]
fn only_admins_and_roles_with_forcelink_open_the_page() {
    let guild = Guild {
        roles: linker(),
        ..each_source()
    };
    let (mut core, now) = guild_core(&guild);
    let refused = officer_opens(&mut core, "link_members", &[OFFICER_ROLE], now);
    assert_eq!(
        private_text(&refused),
        "Only admins and roles with /forcelink can use this page."
    );
    let topic = officer_opens(&mut core, "members_topic", &[OFFICER_ROLE], now);
    assert!(
        !linked_pages(panel_of(&topic))
            .iter()
            .any(|page| page == "link_members"),
        "{topic:?}"
    );

    let roles = [OFFICER_ROLE, LINKER_ROLE];
    let topic = officer_opens(&mut core, "members_topic", &roles, now);
    assert!(
        linked_pages(panel_of(&topic))
            .iter()
            .any(|page| page == "link_members")
    );
    let opened = officer_opens(&mut core, "link_members", &roles, now);
    assert!(card(&opened).contains("**5 members aren't linked**"));
    let review = |roles: &[u64]| {
        member_press(
            &format!("cfg:{PANEL}:link_members:review"),
            &[],
            roles,
            false,
            "b1",
        )
    };
    let reviewed = core.handle(review(&roles), now);
    assert!(card(&reviewed).contains("· 1 of 5"), "{reviewed:?}");
    let refused = core.handle(review(&[OFFICER_ROLE]), now);
    assert_eq!(
        private_text(&refused),
        "Only admins and roles with /forcelink can use this page."
    );
}

#[test]
fn an_admin_without_a_forcelink_role_opens_the_page() {
    let (mut core, now) = guild_core(&each_source());
    let opened = officer_opens(&mut core, "link_members", &[ADMIN_ROLE], now);
    assert!(card(&opened).contains("**5 members aren't linked**"));
}

// Mossy's profile names a second member after the card showed the first, and before the card
// can show the change. Link links the member on the card.
#[test]
fn link_links_the_member_that_the_card_shows() {
    let guild = each_source();
    let (mut core, now) = guild_core(&guild);
    admin_opens(&mut core, now);
    core.handle(
        Event::ServerMembers {
            server: Some(SERVER),
            read: ServerMemberRead::Members(guild.server.clone()),
        },
        now,
    );
    let mossy = uuid_for("Mossy");
    let shown = press(&mut core, "pick", &[mossy.as_str()], now);
    assert!(
        card(&shown).contains("Suggested: **Sir Mossy (EU)** · @harbor\\_light"),
        "{}",
        card(&shown)
    );
    let named = super::player_links::named(Some("rockgarden"));
    core.handle(fetched(Fetch::Player(mossy), &named), now);
    let linked = press(&mut core, "link", &[], now);
    assert!(
        linked.contains(&Action::Save(Part::Links(vec![
            link(109, "OldFern"),
            link(104, "Mossy")
        ]))),
        "{linked:?}"
    );
}

// A new list a minute later, which a second panel's Members page asks for, with a name that the
// player directory is still looking up. The time returned is after the list.
fn list_again(core: &mut Core, players: &[&str], now: Instant) -> Instant {
    let later = now + Duration::from_secs(61);
    let mut open = super::panel::member_press("open:members", &[], &[ADMIN_ROLE], false, "t9");
    if let Event::SlashCommand(command) = &mut open {
        command.interaction.id = id(950);
    }
    let opened = core.handle(open, later);
    sends_over_time(core, opened, later);
    let listed = later + Duration::from_secs(6);
    for text in super::queries::INFO {
        core.handle(line(text), listed);
    }
    feed(core, guild_list(players), listed);
    listed
}

#[test]
fn link_skips_a_member_who_left_the_guild_since_the_card_showed() {
    let (mut core, now) = page_core(&each_source());
    let mossy = uuid_for("Mossy");
    press(&mut core, "pick", &[mossy.as_str()], now);
    core.handle(line("[VIP] Mossy left the guild!"), now);
    let skipped = press(&mut core, "link", &[], now);
    assert_eq!(links_made(&skipped), 0, "{skipped:?}");
    let shown = card(&skipped);
    assert!(shown.contains("· 4 of 5"), "{shown}");
    assert!(
        shown.ends_with(
            "Mossy isn't in the guild anymore, so they weren't linked.\n\
             -# 0 linked · 1 skipped"
        ),
        "{shown}"
    );
}

#[test]
fn a_pick_waits_while_the_member_list_cannot_tell_that_the_player_is_in_the_guild() {
    let (mut core, now) = page_core(&each_source());
    let mossy = uuid_for("Mossy");
    press(&mut core, "pick", &[mossy.as_str()], now);
    let players = [
        "Fern_Glade",
        "Lanternmoth",
        "Pebble_Miner",
        "Quill",
        "Stranger",
    ];
    let later = list_again(&mut core, &players, now);
    let refused = press(&mut core, "member", &["105"], later);
    assert_eq!(links_made(&refused), 0, "{refused:?}");
    let shown = card(&refused);
    assert!(shown.contains("· 3 of 5"), "{shown}");
    assert!(
        shown.contains(
            "The bridge can't check right now that Mossy is still in the guild. Try again in a \
             moment."
        ),
        "{shown}"
    );
}

#[test]
fn a_bot_picked_in_the_member_menu_is_refused() {
    let (mut core, now) = page_core(&each_source());
    press(&mut core, "review", &[], now);
    let mut pick = super::panel::panel_press("link_members:member", &["120"], "b1");
    if let Event::Press(press) = &mut pick {
        press.bots = vec![id(120)];
    }
    let refused = core.handle(pick, now);
    assert_eq!(links_made(&refused), 0, "{refused:?}");
    let shown = card(&refused);
    assert!(shown.contains("· 1 of 5"), "{shown}");
    assert!(
        shown.contains("<@120> is a bot. Pick their own account."),
        "{shown}"
    );
}

#[test]
fn link_suggested_leaves_out_a_player_who_left_and_waits_while_the_list_cannot_tell() {
    let (mut core, now) = page_core(&each_source());
    press(&mut core, "suggested", &[], now);
    core.handle(line("[VIP] Lanternmoth left the guild!"), now);
    let summary = press(&mut core, "confirm", &[], now);
    assert_eq!(links_made(&summary), 0, "{summary:?}");
    assert!(
        card(&summary).starts_with("## Link members\n**Linked 0 members.**"),
        "{}",
        card(&summary)
    );

    let (mut core, now) = page_core(&Guild {
        players: &["Lanternmoth", "Mossy"],
        ..each_source()
    });
    press(&mut core, "suggested", &[], now);
    let later = list_again(&mut core, &["Mossy", "Stranger"], now);
    let refused = press(&mut core, "confirm", &[], later);
    assert_eq!(links_made(&refused), 0, "{refused:?}");
    assert!(
        card(&refused).ends_with(
            "Lanternmoth → <@101>\n\
             The bridge can't check right now that these players are still in the guild. Try \
             again in a moment."
        ),
        "{}",
        card(&refused)
    );
}

// A new list has a name in place of Mossy's that no player has at Mojang.
fn mossy_behind_an_old_name(core: &mut Core, now: Instant) -> Instant {
    let players = [
        "Fern_Glade",
        "Lanternmoth",
        "Pebble_Miner",
        "Quill",
        "OldMossy",
    ];
    let later = list_again(core, &players, now);
    core.handle(no_player("oldmossy"), later);
    later
}

#[test]
fn a_pick_links_a_member_whom_the_list_can_show_by_an_old_name_and_leaves_the_guild_roles() {
    let (mut core, now) = page_core(&each_source());
    core.handle(super::starting_cores::bot_has_role_sync_permissions(), now);
    let set = super::panel::panel_press("set:discord.guild_member_roles", &["900"], "b1");
    core.handle(set, now);
    // The end of the sync that the new setting started.
    core.handle(Event::RoleJobDone, now);
    press(&mut core, "pick", &[uuid_for("Mossy").as_str()], now);
    let later = mossy_behind_an_old_name(&mut core, now);
    let linked = press(&mut core, "member", &["105"], later);
    assert_eq!(links_made(&linked), 1, "{linked:?}");
    let saved = Action::Save(Part::Links(vec![link(109, "OldFern"), link(105, "Mossy")]));
    assert!(linked.contains(&saved), "{linked:?}");
    let shown = card(&linked);
    assert!(shown.contains("· 4 of 5"), "{shown}");
    assert!(shown.ends_with("-# 1 linked · 0 skipped"), "{shown}");
    assert!(!shown.contains("weren't linked"), "{shown}");
    // The verified role goes to everyone with a link.
    assert_eq!(role_changes(&linked), [(vec![id(31)], vec![])]);
    core.handle(Event::RoleJobDone, later);

    let named = [
        "Fern_Glade",
        "Lanternmoth",
        "Pebble_Miner",
        "Quill",
        "NewMossy",
    ];
    let mut later = later;
    super::name_changes::reconnect(&mut core, &mut later);
    feed(&mut core, guild_list(&named), later);
    let mossy = format!(r#"{{"id":"{}","name":"NewMossy"}}"#, uuid_for("Mossy"));
    let mut answered = core.handle(fetched(Fetch::UuidOfName("newmossy".into()), &mossy), later);
    // The syncs wait while an earlier read of the linked members runs.
    for _ in 0..2 {
        answered.extend(core.handle(Event::RoleJobDone, later));
    }
    assert_eq!(
        role_changes(&answered),
        [(vec![id(31), id(900)], vec![])],
        "{answered:?}"
    );
}

fn role_changes(actions: &[Action]) -> Vec<(Vec<NonZeroU64>, Vec<NonZeroU64>)> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::SyncRoles(sync) if sync.member == id(105) => {
                Some((sync.add.clone(), sync.remove.clone()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn link_suggested_leaves_out_a_member_whom_the_list_can_show_by_an_old_name() {
    let guild = Guild {
        profiles: &[("Lanternmoth", "lantern.moth"), ("Mossy", "rockgarden")],
        ..each_source()
    };
    let (mut core, now) = page_core(&guild);
    let preview = press(&mut core, "suggested", &[], now);
    assert!(
        card(&preview).contains("Mossy → <@105>"),
        "{}",
        card(&preview)
    );
    let later = mossy_behind_an_old_name(&mut core, now);
    let summary = press(&mut core, "confirm", &[], later);
    let saved = summary.iter().rev().find_map(|action| match action {
        Action::Save(Part::Links(links)) => Some(links),
        _ => None,
    });
    let linked = saved.unwrap_or_else(|| panic!("{summary:?}"));
    assert!(linked.contains(&link(101, "Lanternmoth")), "{linked:?}");
    assert!(!linked.contains(&link(105, "Mossy")), "{linked:?}");
}
