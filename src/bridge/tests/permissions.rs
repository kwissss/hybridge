use super::accounts::forcelink;
use super::invites::{INVITED, in_channel, named, prefix_invite};
use super::moderation::{OFFICER, deferred_privately, result, said, slash_interaction};
use super::panel::{AVATAR, open, panel_of, panel_press, text};
use super::setting_entries::audits;
use super::*;

// A role that is neither an officer role nor an admin role.
const HELPER_ROLE: u64 = 30;

fn slash_invite(roles: &[u64]) -> Event {
    Event::SlashCommand(SlashCommand {
        interaction: slash_interaction("t1"),
        name: "invite".into(),
        arguments: vec!["Steve".into()],
        channel: OTHER_CHANNEL,
        user: OFFICER,
        author: user("Alice"),
        roles: roles
            .iter()
            .map(|&role| NonZeroU64::new(role).unwrap())
            .collect(),
        manager: false,
        server: Some(SERVER),
    })
}

// An admin opens the Permissions page and picks the role to change.
fn pick_role(core: &mut Core, role: u64, now: Instant) {
    open(core, now);
    core.handle(panel_press("area:permissions", &[], "t2"), now);
    core.handle(
        panel_press("permissions:role", &[&role.to_string()], "t3"),
        now,
    );
}

#[test]
fn a_role_given_invite_on_the_page_invites_with_the_slash_command_and_the_prefix() {
    let (mut core, now) = ready_core_with(named());
    pick_role(&mut core, HELPER_ROLE, now);
    core.handle(panel_press("permissions:command:invite", &[], "t4"), now);
    let actions = core.handle(slash_invite(&[HELPER_ROLE]), now);
    assert_eq!(actions[..1], [deferred_privately("t1")]);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame(format!("g invite {STEVE}"))]
    );
    let shown = "Hybridge invited **[VIP] Steve**. They have 5 minutes to accept.";
    assert_eq!(
        core.handle(line(INVITED), now)[..2],
        [
            result(slash_interaction("t1"), shown, GREEN),
            log_entry(
                "📨",
                "Player invited",
                GREEN,
                Some(STEVE),
                &[("Player", "Steve"), ("By", "<@7>")],
                2
            ),
        ]
    );
    let later = now + Duration::from_secs(10);
    let actions = core.handle(prefix_invite("Steve", &[HELPER_ROLE]), later);
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [Action::SendInGame(format!("g invite {STEVE}"))]
    );
    assert_eq!(
        core.handle(line(INVITED), later)[..1],
        [in_channel(said(shown, GREEN))]
    );
}

#[test]
fn a_role_without_the_command_gets_the_same_refusal_as_before() {
    let kept = Kept {
        role_permissions: vec![RolePermissions {
            role: NonZeroU64::new(HELPER_ROLE).unwrap(),
            commands: vec!["kick".into()],
            turned_off: Vec::new(),
            rank_ceiling: None,
        }],
        ..named()
    };
    let (mut core, now) = ready_core_with(kept);
    let text = "Only officers can use /invite.";
    assert_eq!(
        core.handle(slash_invite(&[HELPER_ROLE]), now),
        [
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::PrivateCard(refused_card("Only officers can use `/invite`.")),
            },
            refusal_at("/invite Steve", text, Some(STEVE), 2),
        ]
    );
    assert_eq!(
        core.handle(prefix_invite("Steve", &[HELPER_ROLE]), now),
        [
            in_channel(refused_card("Only officers can use `/invite`.")),
            refusal_at("/invite Steve", text, Some(STEVE), 2),
        ]
    );
    assert_eq!(sends_over_time(&mut core, vec![], now), []);
}

fn helper(commands: &[&str], rank_ceiling: Option<&str>) -> RolePermissions {
    RolePermissions {
        role: NonZeroU64::new(HELPER_ROLE).unwrap(),
        commands: commands.iter().map(|&name| name.into()).collect(),
        turned_off: Vec::new(),
        rank_ceiling: rank_ceiling.map(Rank::from),
    }
}

fn saved(actions: &[Action]) -> Vec<&Part> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Save(part) => Some(part),
            _ => None,
        })
        .collect()
}

#[test]
fn each_change_on_the_page_is_saved_and_audited() {
    let (mut core, now) = ready_core();
    pick_role(&mut core, HELPER_ROLE, now);
    let given = core.handle(panel_press("permissions:command:invite", &[], "t4"), now);
    assert_eq!(
        saved(&given),
        [&Part::RolePermissions(vec![helper(&["invite"], None)])]
    );
    let entry = Card {
        footnote: None,
        spaced: false,
        undivided_buttons: false,
        color: Some(YELLOW),
        head: Some(CardHead::Picture(AVATAR.into())),
        waits: None,
        sections: vec![
            "**Setting changed**\n\
            Commands for <@&30> · Staff › Permissions\n\
            **Before:** none\n\
            **After:** /invite\n\
            -# By <@7> · <t:1700000002:f>"
                .into(),
        ],
        buttons: Vec::new(),
    };
    assert!(given.contains(&audited(entry)), "{given:?}");
    let shown = text(panel_of(&given));
    assert!(
        shown.contains("<@&30> · /invite · no rank ceiling"),
        "{shown}"
    );
    let ceiling = core.handle(panel_press("permissions:rank", &["rank:Member"], "t5"), now);
    assert_eq!(
        saved(&ceiling),
        [&Part::RolePermissions(vec![helper(
            &["invite"],
            Some("Member")
        )])]
    );
    assert_eq!(
        audits(&ceiling),
        [
            "Highest rank that <@&30> may give · Staff › Permissions\n**Before:** none\n**After:** Member"
        ]
    );
    let taken = core.handle(panel_press("permissions:command:invite", &[], "t6"), now);
    assert_eq!(
        saved(&taken),
        [&Part::RolePermissions(vec![helper(&[], Some("Member"))])]
    );
    assert_eq!(
        audits(&taken),
        ["Commands for <@&30> · Staff › Permissions\n**Before:** /invite\n**After:** none"]
    );
    let cleared = core.handle(panel_press("permissions:rank", &["none"], "t7"), now);
    assert_eq!(saved(&cleared), [&Part::RolePermissions(vec![])]);
    assert_eq!(
        audits(&cleared),
        [
            "Highest rank that <@&30> may give · Staff › Permissions\n**Before:** Member\n**After:** none"
        ]
    );
    let shown = text(panel_of(&cleared));
    assert!(shown.contains("No role has permissions yet."), "{shown}");
}

fn select_of(panel: &Panel, id: &str) -> Select {
    panel
        .blocks
        .iter()
        .find_map(|block| match block {
            Block::Select(
                select @ (Select::Choice { id: found, .. } | Select::Roles { id: found, .. }),
            ) if found == id => Some(select.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no select {id} in {panel:?}"))
}

#[test]
fn a_kept_rank_ceiling_shows_on_the_page_after_a_restart() {
    let kept = Kept {
        role_permissions: vec![helper(&["invite", "kick"], Some("Officer"))],
        ..Kept::default()
    };
    let (mut core, now) = ready_core_with(kept);
    open(&mut core, now);
    let page = core.handle(panel_press("area:permissions", &[], "t2"), now);
    let shown = text(panel_of(&page));
    assert!(
        shown.contains("<@&30> · /invite, /kick · gives ranks up to Officer"),
        "{shown}"
    );
    let picked = core.handle(panel_press("permissions:role", &["30"], "t3"), now);
    assert_eq!(
        select_of(panel_of(&picked), "cfg:900:permissions:rank"),
        Select::Choice {
            id: "cfg:900:permissions:rank".into(),
            placeholder: "Highest rank".into(),
            options: vec![
                ("No rank ceiling".into(), "none".into()),
                ("Officer".into(), "rank:Officer".into()),
            ],
            selected: "rank:Officer".into(),
        }
    );
}

#[test]
fn the_access_page_leads_to_the_permissions_page() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let access = core.handle(panel_press("area:access", &[], "t2"), now);
    let buttons: Vec<(String, String)> = panel_of(&access)
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Section { text, button } => Some((text.clone(), button.id.clone())),
            _ => None,
        })
        .collect();
    assert!(
        buttons.contains(&(
            "🎚️\u{2002}**Command permissions**\nTurns single commands on or off for a role.".into(),
            "cfg:900:area:permissions".into()
        )),
        "{buttons:?}"
    );
}

#[test]
fn the_command_toggles_of_a_role_have_a_line_that_explains_them() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    core.handle(panel_press("area:permissions", &[], "t2"), now);
    let picked = core.handle(panel_press("permissions:role", &["30"], "t3"), now);
    let shown = text(panel_of(&picked));
    assert!(
        shown.contains("**Commands for <@&30>**\nMembers with this role can use the green ones.\n"),
        "{shown}"
    );
}

fn role_row(role: u64, commands: &[&str], turned_off: &[&str]) -> RolePermissions {
    RolePermissions {
        role: NonZeroU64::new(role).unwrap(),
        commands: commands.iter().map(|&name| name.into()).collect(),
        turned_off: turned_off.iter().map(|&name| name.into()).collect(),
        rank_ceiling: None,
    }
}

#[test]
fn an_officer_role_loses_a_command_that_an_admin_turns_off_and_gets_it_back() {
    let (mut core, now) = ready_core_with(named());
    pick_role(&mut core, OFFICER_ROLE, now);
    let off = core.handle(panel_press("permissions:command:invite", &[], "t4"), now);
    assert_eq!(
        saved(&off),
        [&Part::RolePermissions(vec![role_row(
            OFFICER_ROLE,
            &[],
            &["invite"]
        )])]
    );
    assert_eq!(
        audits(&off),
        [
            "Commands for <@&21> · Staff › Permissions\n**Before:** every moderation command\n**After:** every moderation command but /invite"
        ]
    );
    let text = "Your roles can't use /invite.";
    assert_eq!(
        core.handle(slash_invite(&[OFFICER_ROLE]), now),
        [
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::PrivateCard(refused_card("Your roles can't use `/invite`.")),
            },
            refusal_at("/invite Steve", text, Some(STEVE), 2),
        ]
    );
    let on = core.handle(panel_press("permissions:command:invite", &[], "t5"), now);
    assert_eq!(saved(&on), [&Part::RolePermissions(vec![])]);
    let later = now + Duration::from_secs(10);
    let actions = core.handle(slash_invite(&[OFFICER_ROLE]), later);
    assert_eq!(actions[..1], [deferred_privately("t1")]);
}

// A member gets each command that any of their roles allows, and an admin gets every command.
#[test]
fn any_role_that_allows_a_command_gives_it() {
    let kept = || Kept {
        role_permissions: vec![
            role_row(OFFICER_ROLE, &[], &["invite"]),
            role_row(HELPER_ROLE, &["invite"], &[]),
        ],
        ..named()
    };
    for roles in [[OFFICER_ROLE, HELPER_ROLE], [OFFICER_ROLE, ADMIN_ROLE]] {
        let (mut core, now) = ready_core_with(kept());
        let actions = core.handle(slash_invite(&roles), now);
        assert_eq!(actions[..1], [deferred_privately("t1")], "{roles:?}");
    }
}

fn buttons(panel: &Panel) -> Vec<(String, Style)> {
    panel
        .blocks
        .iter()
        .flat_map(|block| match block {
            Block::Buttons(buttons) => buttons.clone(),
            Block::Section { button, .. } => vec![button.clone()],
            _ => Vec::new(),
        })
        .map(|button| (button.label, button.style))
        .collect()
}

#[test]
fn an_officer_role_shows_every_moderation_command_on_and_forcelink_off() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    core.handle(panel_press("area:permissions", &[], "t2"), now);
    let picked = core.handle(panel_press("permissions:role", &["21"], "t3"), now);
    let shown = text(panel_of(&picked));
    assert!(
        shown.contains(
            "**Commands for <@&21>**\nOfficer roles start with every moderation command. \
             Turn off the ones this role shouldn't use.\n"
        ),
        "{shown}"
    );
    assert!(
        shown.contains(
            "**/forcelink**\nLink a Discord member to a Minecraft account, without proof."
        ),
        "{shown}"
    );
    let buttons = buttons(panel_of(&picked));
    let toggles: Vec<&(String, Style)> = buttons
        .iter()
        .filter(|(label, _)| label.starts_with('/'))
        .collect();
    assert_eq!(toggles.len(), 13, "{buttons:?}");
    assert!(
        toggles.iter().all(|(_, style)| *style == Style::Success),
        "{buttons:?}"
    );
    assert!(
        buttons.contains(&("Off".into(), Style::Secondary)),
        "{buttons:?}"
    );
}

#[test]
fn a_role_given_forcelink_on_the_page_force_links() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(forcelink(3, &[HELPER_ROLE], "7", "Steve"), now),
        [reply(
            "t9",
            refused_card("Only admins can use `/forcelink`."),
            true
        )]
    );
    pick_role(&mut core, HELPER_ROLE, now);
    let given = core.handle(panel_press("permissions:command:forcelink", &[], "t4"), now);
    assert_eq!(
        saved(&given),
        [&Part::RolePermissions(vec![helper(&["forcelink"], None)])]
    );
    assert!(
        buttons(panel_of(&given)).contains(&("On".into(), Style::Success)),
        "{given:?}"
    );
    assert_eq!(
        core.handle(forcelink(3, &[HELPER_ROLE], "7", "Steve"), now),
        [
            Action::Respond {
                interaction: interaction("t9"),
                response: Response::Deferred { ephemeral: true },
            },
            Action::Fetch(Fetch::UuidOfName("steve".into())),
        ]
    );
}
