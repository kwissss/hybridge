// A player who is linked to a Discord member, and another member who asks for the link.
use super::accounts::{code_of, forcelink, link_slash};
use super::join_links::links_saved;
use super::leaving_join_roles::first_list_without_steve;
use super::link_answers::{CodeCard, Gives, code_after, code_in, linked_card, mismatch};
use super::link_message_form::form;
use super::members_page::{feed, fetches, list_of, listed};
use super::player_links::{id, link, named, press};
use super::replaced_links::last_name;
use super::roles::{read_members, synced_settings};
use super::*;

// Member 7 is linked to Steve.
fn taken() -> (Core, Instant) {
    core_with_bot_access(synced_settings())
}

fn by_command() -> Event {
    link_slash(8, "t1", &["Steve"])
}

fn by_form() -> Event {
    let mut event = form("Steve");
    if let Event::Press(press) = &mut event {
        press.user = id(8);
    }
    event
}

fn profile(discord: &str) -> Event {
    fetched(Fetch::Player(STEVE), &named(Some(discord)))
}

fn answered(actions: &[Action]) -> &Card {
    let mut cards = actions.iter().filter_map(|action| match action {
        Action::EditResponse { card, .. } => Some(card),
        _ => None,
    });
    let card = cards.next().expect("an answer");
    assert_eq!(cards.next(), None, "one answer");
    card
}

// The answer gives a code to member 8, who has no link.
fn assert_code(actions: &[Action], only_members: bool) -> String {
    let card = answered(actions);
    let code = code_in(card);
    let why = refused_card("**Steve is already linked to another Discord account.**");
    let expected = CodeCard {
        only_members,
        ..code_after(why, &code)
    };
    assert_eq!(*card, expected.card());
    code
}

fn assert_kept(actions: &[Action], case: &str) {
    assert_eq!(links_saved(actions), Vec::<&[Link]>::new(), "{case}");
    let syncs = |action: &Action| matches!(action, Action::SyncRoles(_));
    assert!(!actions.iter().any(syncs), "{case}: {actions:?}");
}

fn steve_types(core: &mut Core, code: &str, now: Instant) -> Vec<Action> {
    let typed = format!("Guild > [VIP] Steve [Officer]: !link {code}");
    core.handle(line(&typed), now)
}

// The list shows a name that Mojang gives no player, which can be an old name of Steve.
fn list_with_an_old_name(core: &mut Core, now: Instant) {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(""),
        line("                             -- Member --"),
        listed("OldSteve ●  ", &[true]),
    ]);
    feed(core, list, now);
    core.handle(last_name(), now);
    core.handle(no_player("oldsteve"), now);
}

#[test]
fn a_profile_does_not_take_the_link_of_another_member() {
    type Lists = fn(&mut Core, Instant);
    let lists: [(&str, Lists, Option<bool>); 4] = [
        (
            "in the guild",
            |core, now| {
                read_members(core, now);
            },
            Some(false),
        ),
        ("no list yet", |_, _| {}, Some(true)),
        ("maybe renamed", list_with_an_old_name, Some(true)),
        (
            "outside the guild",
            |core, now| {
                first_list_without_steve(core, now);
            },
            None,
        ),
    ];
    for (guild, list, only_members) in lists {
        for (way, asks) in [("/link", by_command()), ("the form", by_form())] {
            let case = format!("{way}, {guild}");
            let (mut core, now) = taken();
            list(&mut core, now);
            core.handle(asks, now);
            let actions = core.handle(profile("alice"), now);
            assert_kept(&actions, &case);
            match only_members {
                Some(only_members) => {
                    let code = assert_code(&actions, only_members);
                    let typed = steve_types(&mut core, &code, now);
                    assert_eq!(links_saved(&typed), [[link(8, "Steve")]], "{case}");
                }
                None => assert_eq!(
                    *answered(&actions),
                    refused_card(
                        "Steve is already linked to another Discord account. Ask an admin to change it."
                    ),
                    "{case}"
                ),
            }
        }
    }
}

#[test]
fn a_kept_profile_does_not_take_the_link_of_another_member() {
    let (mut core, now) = taken();
    let mut other = link_slash(9, "t2", &["Steve"]);
    if let Event::SlashCommand(slash) = &mut other {
        slash.author.username = "bob".into();
    }
    core.handle(other, now);
    core.handle(profile("alice"), now);
    let actions = core.handle(by_command(), now);
    assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
    assert_kept(&actions, "a kept answer");
    assert_code(&actions, true);
}

#[test]
fn a_link_that_is_made_while_the_profile_is_read_stays() {
    let (settings, kept) = synced_settings();
    let unlinked = Kept {
        links: Vec::new(),
        ..kept
    };
    let (mut core, now) = core_with_bot_access((settings, unlinked));
    core.handle(by_command(), now);
    let forced = core.handle(forcelink(3, &[ADMIN_ROLE], "7", "Steve"), now);
    assert_eq!(links_saved(&forced), [[link(7, "Steve")]]);
    let actions = core.handle(profile("alice"), now);
    assert_kept(&actions, "a link made during the read");
    assert_code(&actions, true);
}

#[test]
fn a_profile_that_names_somebody_else_does_not_tell_that_the_player_is_linked() {
    let (mut core, now) = taken();
    core.handle(by_command(), now);
    let actions = core.handle(profile("bob"), now);
    assert_eq!(
        *answered(&actions),
        mismatch("Steve", Some("bob"), Gives::Reason)
    );
    assert_kept(&actions, "another name");
}

#[test]
fn a_member_links_their_own_player_again_with_the_profile() {
    let (mut core, now) = taken();
    core.handle(link_slash(7, "t1", &["Steve"]), now);
    let actions = core.handle(profile("alice"), now);
    assert_eq!(*answered(&actions), linked_card("**Steve**"));
    assert_eq!(links_saved(&actions), [[link(7, "Steve")]]);
}

// Each case has the links before the code, and the entry.
#[test]
fn a_code_that_takes_the_link_of_another_member_writes_one_audit_entry() {
    let replaces = |links| {
        let facts = [
            ("Player", "Steve"),
            ("Member", "<@8>"),
            ("Replaces", links),
            ("By", "Link code"),
        ];
        log_entry("🔗", "Account linked", GREEN, Some(STEVE), &facts, 2)
    };
    // The bridge doesn't know the name of Alex.
    let both = format!("Steve (<@7>), {ALEX} (<@8>)");
    for (case, links, expected) in [
        (
            "another member's link",
            vec![link(7, "Steve")],
            Some(replaces("Steve (<@7>)")),
        ),
        (
            "both links",
            vec![link(7, "Steve"), link(8, "Alex")],
            Some(replaces(&both)),
        ),
        ("the member's own link", vec![link(8, "Alex")], None),
        ("the same link", vec![link(8, "Steve")], None),
        ("no link", vec![], None),
    ] {
        let (settings, kept) = synced_settings();
        let (mut core, now) = core_with_bot_access((settings, Kept { links, ..kept }));
        let code = code_of(&core.handle(press("link-code", 8), now));
        let actions = steve_types(&mut core, &code, now);
        assert_eq!(links_saved(&actions), [[link(8, "Steve")]], "{case}");
        let entries: Vec<&Action> = (actions.iter())
            .filter(|action| matches!(action, Action::Audit { .. }))
            .collect();
        assert_eq!(entries, Vec::from_iter(&expected), "{case}");
    }
}
