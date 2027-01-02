// The answers about links name the player in Discord markdown, so the name shows escaped there.
// The same answer in the game keeps the name as it is.
use super::accounts::{forcelink, link_slash, unlink_slash};
use super::discord_inputs::discord;
use super::leaving_join_roles::first_list_without_steve;
use super::moderation::officer_slash;
use super::player_links::{HYPIXEL_PLAYER, directory_knows, link, mojang, uuid_for};
use super::*;

const STEVE_K: &str = "_Steve_K_";

// Member 9 is linked to _Steve_K_.
fn linked() -> Kept {
    Kept {
        links: vec![link(9, STEVE_K)],
        player_names: directory_knows(&[STEVE_K]),
        ..Kept::default()
    }
}

fn first_card(actions: &[Action]) -> &str {
    match actions.iter().find_map(|action| match action {
        Action::Respond {
            response: Response::Card(card) | Response::PrivateCard(card),
            ..
        }
        | Action::EditResponse { card, .. }
        | Action::Reply { card, .. } => Some(card),
        _ => None,
    }) {
        Some(card) => &card.sections[0],
        None => panic!("no card: {actions:?}"),
    }
}

fn code_of(actions: &[Action]) -> String {
    let text = first_card(actions);
    let start = text.find("!link ").expect("the reply names the command") + 6;
    text[start..start + 6].to_string()
}

#[test]
fn a_code_link_escapes_the_name_on_discord_only() {
    let (mut core, now) = ready_core();
    let code = code_of(&core.handle(link_slash(7, "t1", &[""]), now));
    let later = now + Duration::from_secs(5);
    core.handle(
        line(&format!("Guild > [VIP] _Steve_K_ [Member]: !link {code}")),
        later,
    );
    let actions = core.handle(mojang(STEVE_K), later);
    assert_eq!(
        first_card(&actions),
        "**Link**\nYou are linked to \\_Steve\\_K\\_."
    );
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [gc(
            "_Steve_K_ is now linked to alice on Discord. Not yours? Use !unlink."
        )]
    );
}

#[test]
fn a_code_from_an_author_whom_mojang_cannot_name_escapes_the_name_on_discord_only() {
    let (mut core, now) = ready_core();
    let code = code_of(&core.handle(link_slash(7, "t1", &[""]), now));
    let later = now + Duration::from_secs(5);
    core.handle(
        line(&format!("Guild > [VIP] _Steve_K_ [Member]: !link {code}")),
        later,
    );
    let actions = core.handle(no_player("_steve_k_"), later);
    assert_eq!(
        first_card(&actions),
        "**Link**\nNo player is named \\_Steve\\_K\\_."
    );
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [gc("No player is named _Steve_K_.")]
    );
}

#[test]
fn the_hints_to_a_linked_member_escape_the_name() {
    let (mut core, now) = connected_core_with(linked());
    core.handle(Event::Connected(Side::Discord), now);
    let mut hint = discord("Alice", "!link");
    if let Event::DiscordMessage(message) = &mut hint {
        message.user = NonZeroU64::new(9).unwrap();
    }
    assert_eq!(
        first_card(&core.handle(hint, now)),
        "**Link**\nYou are linked to \\_Steve\\_K\\_. Run /link to link another account, or /unlink to remove the link."
    );
    let code = core.handle(link_slash(9, "t1", &[""]), now);
    assert!(
        first_card(&code).starts_with("**Link**\nYou're linked to \\_Steve\\_K\\_. To link"),
        "{code:?}"
    );
}

#[test]
fn a_force_link_escapes_the_names_in_its_answer_and_audit_entry() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(7, "_Alex_"), link(8, STEVE_K)],
        player_names: directory_knows(&["_Alex_"]),
        ..Kept::default()
    });
    core.handle(forcelink(3, &[ADMIN_ROLE], "7", STEVE_K), now);
    let text = "<@7> is linked to \\_Steve\\_K\\_. It replaces their link to \\_Alex\\_. It replaces the link of <@8> to \\_Steve\\_K\\_.";
    let facts = [
        ("Player", "\\_Steve\\_K\\_"),
        ("Member", "<@7>"),
        ("Replaces", "\\_Alex\\_ (<@7>), \\_Steve\\_K\\_ (<@8>)"),
        ("By", "<@3>"),
    ];
    let linked = Some(uuid_for(STEVE_K));
    let answered = core.handle(mojang(STEVE_K), now);
    assert_eq!(first_card(&answered), format!("**Force link**\n{text}"));
    assert!(
        answered.contains(&log_entry("🔗", "Account linked", GREEN, linked, &facts, 2)),
        "{answered:?}"
    );
}

#[test]
fn an_unlink_escapes_the_name() {
    let removed = "**Unlink**\nThe link to \\_Steve\\_K\\_ is removed.";
    let (mut core, now) = connected_core_with(linked());
    assert_eq!(
        first_card(&core.handle(unlink_slash(9, "", &[]), now)),
        removed
    );
    let (mut core, now) = connected_core_with(linked());
    let actions = core.handle(unlink_slash(3, "_steve_k_", &[ADMIN_ROLE]), now);
    assert_eq!(first_card(&actions[1..]), removed);
    let (mut core, now) = connected_core_with(Kept::default());
    core.handle(unlink_slash(3, "_Nobody_", &[ADMIN_ROLE]), now);
    assert_eq!(
        first_card(&core.handle(no_player("_nobody_"), now)),
        "**Unlink**\nNo player is named \\_Nobody\\_."
    );
}

fn profile_link(player: &str) -> Event {
    let mut event = link_slash(7, "t1", &[player]);
    if let Event::SlashCommand(slash) = &mut event {
        slash.author.username = "kwis.".into();
    }
    event
}

#[test]
fn a_link_by_the_hypixel_profile_escapes_the_name() {
    let mojang_k = format!(r#"{{"id":"{POLARBLUNK}","name":"_Polar_"}}"#);
    let (mut core, now) = ready_core();
    core.handle(profile_link("_Polar_"), now);
    core.handle(fetched(Fetch::UuidOfName("_polar_".into()), &mojang_k), now);
    let actions = core.handle(fetched(Fetch::Player(POLARBLUNK), HYPIXEL_PLAYER), now);
    assert_eq!(
        first_card(&actions),
        "**Link**\nYou are linked to \\_Polar\\_."
    );
    let (mut core, now) = ready_core();
    let mut other = profile_link("_Polar_");
    if let Event::SlashCommand(slash) = &mut other {
        slash.author.username = "alice".into();
    }
    core.handle(other, now);
    core.handle(fetched(Fetch::UuidOfName("_polar_".into()), &mojang_k), now);
    let actions = core.handle(fetched(Fetch::Player(POLARBLUNK), HYPIXEL_PLAYER), now);
    assert_eq!(
        first_card(&actions),
        "**Link**\n\\_Polar\\_'s Hypixel profile names another Discord account. Hybridge can read the profile again <t:1700000302:R>. Guild members can run /link without a name to link with a code now."
    );
    let (mut core, now) = ready_core();
    core.handle(profile_link("_Nobody_"), now);
    assert_eq!(
        first_card(&core.handle(no_player("_nobody_"), now)),
        "**Link**\nNo player is named \\_Nobody\\_."
    );
}

#[test]
fn the_answers_and_the_audit_entry_about_another_members_link_escape_the_name() {
    let asks = |core: &mut Core, now| {
        core.handle(profile_link(STEVE_K), now);
        let steve_k = Fetch::Player(uuid_for(STEVE_K));
        core.handle(fetched(steve_k, HYPIXEL_PLAYER), now)
    };
    let (mut core, now) = ready_core_with(linked());
    first_list_without_steve(&mut core, now);
    let refused = asks(&mut core, now);
    assert_eq!(
        first_card(&refused),
        "**Link**\n\\_Steve\\_K\\_ is already linked to another Discord account. Ask an admin to change it."
    );
    let (mut core, now) = ready_core_with(linked());
    let given = asks(&mut core, now);
    let taken = "**Link**\n\\_Steve\\_K\\_ is already linked to another Discord account.\n";
    assert!(first_card(&given).starts_with(taken), "{given:?}");
    let typed = format!(
        "Guild > [VIP] _Steve_K_ [Member]: !link {}",
        code_of(&given)
    );
    let moved = core.handle(line(&typed), now);
    let facts = [
        ("Player", "\\_Steve\\_K\\_"),
        ("Member", "<@7>"),
        ("Replaces", "\\_Steve\\_K\\_ (<@9>)"),
        ("By", "Link code"),
    ];
    let linked = Some(uuid_for(STEVE_K));
    let audit = log_entry("🔗", "Account linked", GREEN, linked, &facts, 2);
    assert!(moved.contains(&audit), "{moved:?}");
}

#[test]
fn the_notice_of_a_muted_linked_member_escapes_the_name() {
    let (mut core, now) = connected_core_with(linked());
    core.handle(line("[MVP++] Boss has muted [VIP] _Steve_K_ for 1h"), now);
    let mut said = discord("Alice", "hi");
    if let Event::DiscordMessage(message) = &mut said {
        message.user = NonZeroU64::new(9).unwrap();
    }
    assert_eq!(
        first_card(&core.handle(said, now)),
        "Alice, \\_Steve\\_K\\_ is muted in guild chat for 1h 0m more, so this message didn't reach the game."
    );
}

#[test]
fn an_officers_end_of_an_inactivity_notice_escapes_the_name() {
    let (mut core, now) = ready_core_with(Kept {
        inactivity_notices: vec![InactivityNotice {
            member: NonZeroU64::new(9).unwrap(),
            reason: "vacation".into(),
            until: wall(86_400),
        }],
        ..linked()
    });
    let actions = core.handle(officer_slash("back", &["_steve_k_"], "t1"), now);
    assert_eq!(
        first_card(&actions),
        "✅\u{2002}**\\_Steve\\_K\\_'s inactivity notice ended.**"
    );
    let actions = core.handle(officer_slash("back", &["_Steve_K_"], "t2"), now);
    assert_eq!(
        first_card(&actions),
        "❌\u{2002}\\_Steve\\_K\\_ has no inactivity notice. Check the name, or see who is away on the Members page."
    );
}

#[test]
fn an_officers_inactivity_notice_escapes_the_name() {
    let (mut core, now) = ready_core_with(linked());
    let set = officer_slash("inactivity", &["2 weeks", "", "_steve_k_"], "t1");
    let actions = core.handle(set, now);
    assert_eq!(
        first_card(&actions),
        "✅\u{2002}**\\_Steve\\_K\\_'s inactivity notice is set.**\nIt ends on <t:1701209602:f>, <t:1701209602:R>."
    );
    let small = "-# If you want to remove it, run `/back _Steve_K_`.";
    assert!(format!("{actions:?}").contains(small), "{actions:?}");
    let posted = actions.iter().find_map(|action| match action {
        Action::PostCard { card, .. } => Some(card.sections[0].as_str()),
        _ => None,
    });
    assert_eq!(
        posted,
        Some("**Alice** set an inactivity notice for **\\_Steve\\_K\\_**")
    );
}
