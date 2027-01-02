// A press on Join without a link: the button to link, and the sign-up that the link finishes.
use super::accounts::link_slash;
use super::auto_ranks::profile;
use super::coleweight::{at_place, coleweight};
use super::competition_world::{World, november};
use super::invite_ranks::ranked_guild;
use super::link_answers::{Gives, code_after, code_in, linked_card, mismatch, no_reason};
use super::link_message::link_button;
use super::lookups::profiles;
use super::member_list::read_list;
use super::panel::{member_press, panel_press};
use super::player_links::{id, link, named, press};
use super::waitlist::open_waitlist;
use super::waitlist_level::{JOINED, LEFT_FIRST, level_200};
use super::*;

const WAITLIST: &str = "waitlist";
const UNDO: &str = "-# If this isn't your account, run `/unlink`.";

// The answer to a press on Join without a link. The place is where the member pressed it.
pub(super) fn link_first(place: &str) -> Card {
    Card {
        undivided_buttons: true,
        buttons: vec![Button {
            id: format!("link-message:link:{place}"),
            ..link_button()
        }],
        ..untitled("Link your Minecraft account first.", YELLOW)
    }
}

fn form(place: &str, player: &str, member: u64) -> Event {
    Event::Press(Press {
        kind: PressKind::Form,
        values: vec![player.into()],
        user: id(member),
        ..control_press(interaction("f1"), format!("link-message:name:{place}"))
    })
}

fn opens_form(place: &str) -> Response {
    Response::Modal {
        id: format!("link-message:name:{place}"),
        title: "Link your account".into(),
        label: "Minecraft name".into(),
        description: "Hybridge checks your Hypixel profile for your Discord name.".into(),
    }
}

// The one private answer, as a new response or as the edit of an earlier one.
pub(super) fn answered(actions: &[Action]) -> &Card {
    let cards: Vec<&Card> = (actions.iter())
        .filter_map(|action| match action {
            Action::EditResponse { card, .. }
            | Action::Respond {
                response: Response::PrivateCard(card),
                ..
            } => Some(card),
            _ => None,
        })
        .collect();
    assert_eq!(cards.len(), 1, "{actions:?}");
    cards[0]
}

// The answer of the press stands after the sentence about the link.
fn linked_and(player: &str, then: &str, color: u32) -> Card {
    let text = format!("✅\u{2002}You are now linked to **{player}**. {then}");
    sectioned(&[&text, UNDO], color)
}

fn responses(actions: &[Action]) -> Vec<&Response> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Respond { response, .. } => Some(response),
            _ => None,
        })
        .collect()
}

fn links_in(actions: &[Action]) -> Option<&Vec<Link>> {
    actions.iter().find_map(|action| match action {
        Action::Save(Part::Links(links)) => Some(links),
        _ => None,
    })
}

// The place of Winter Rush, which starts on the 16th. Member 9 has no link.
fn winter_rush(world: &World) -> String {
    format!("competition:{}", world.stored()[0].id)
}

fn planned(name: &str) -> (World, String) {
    let mut world = World::new(name);
    assert_eq!(world.plan("Winter Rush", "2023-11-16", "2023-11-18"), None);
    world.wait(5);
    world.forget();
    let place = winter_rush(&world);
    (world, place)
}

fn join(place: &str, member: u64) -> Event {
    press(&format!("{place}:join"), member)
}

fn signed_up(world: &World) -> Vec<PlayerUuid> {
    world.stored()[0].sign_ups.iter().copied().collect()
}

const BOB_JOINED: &str = "**Bob** signed up for **Winter Rush**. It starts <t:1700092800:R>.";

#[test]
fn a_press_on_a_competition_links_and_signs_up_in_one_go() {
    let (mut world, place) = planned("link-and-sign-up");
    let refused = world.handle(join(&place, 9));
    assert_eq!(*answered(&refused), link_first(&place));
    let opened = world.handle(press(&format!("link-message:link:{place}"), 9));
    assert_eq!(responses(&opened), [&opens_form(&place)]);

    world.handle(form(&place, "Bob", 9));
    assert_eq!(signed_up(&world), []);
    let read = world.handle(fetched(Fetch::Player(BOB), &named(Some("alice"))));
    assert_eq!(*answered(&read), linked_and("Bob", BOB_JOINED, GREEN));
    assert_eq!(signed_up(&world), [BOB]);
    // The link is kept, so Leave works now.
    let left = world.presses(&format!("{place}:leave"), 9);
    assert_eq!(left, "**Bob** is no longer signed up for **Winter Rush**.");
}

#[test]
fn try_again_and_the_code_after_a_press_on_a_competition_still_sign_up() {
    for by_code in [false, true] {
        let (mut world, place) = planned(&format!("link-again-{by_code}"));
        world.handle(form(&place, "Bob", 9));
        let read = world.handle(fetched(Fetch::Player(BOB), &named(None)));
        let card = answered(&read).clone();
        assert_eq!(
            card.sections[0],
            mismatch("Bob", None, Gives::Code).sections[0]
        );
        let again = format!("link-again:code:{BOB}:{place}");
        assert_eq!(card.buttons[0].id, again);
        let linked = if by_code {
            let typed = format!("Guild > [VIP] Bob [Member]: !link {}", code_in(&card));
            world.handle(line(&typed))
        } else {
            world.wait(300);
            world.handle(press(&again, 9));
            world.handle(fetched(Fetch::Player(BOB), &named(Some("alice"))))
        };
        assert_eq!(*answered(&linked), linked_and("Bob", BOB_JOINED, GREEN));
        assert_eq!(signed_up(&world), [BOB]);
    }
}

#[test]
fn without_a_hypixel_key_the_button_gives_a_code_that_signs_up() {
    let (mut world, place) = planned("link-code-only");
    world.settings = world.settings.clone().with_lookups(false);
    world.start_again();
    world.wait(5);
    let refused = world.handle(join(&place, 9));
    assert_eq!(*answered(&refused), link_first(&place));
    let given = world.handle(press(&link_first(&place).buttons[0].id, 9));
    let code = code_in(answered(&given));
    let typed = format!("Guild > [VIP] Bob [Member]: !link {code}");
    let linked = world.handle(line(&typed));
    assert_eq!(*answered(&linked), linked_and("Bob", BOB_JOINED, GREEN));
    assert_eq!(signed_up(&world), [BOB]);
}

// Only the guild's own chats take a code, whatever the member list shows of the player yet.
#[test]
fn a_code_from_a_competition_signs_up_a_member_whom_the_list_lacks() {
    let (mut world, place) = planned("link-code-unlisted");
    world.settings = world.settings.clone().with_lookups(false);
    world.start_again();
    world.wait(5);
    let given = world.handle(press(&link_first(&place).buttons[0].id, 9));
    let code = code_in(answered(&given));
    let typed = format!("Guild > [VIP] Dave [Member]: !link {code}");
    let linked = world.handle(line(&typed));
    let joined = BOB_JOINED.replace("Bob", "Dave");
    assert_eq!(*answered(&linked), linked_and("Dave", &joined, GREEN));
    assert_eq!(signed_up(&world), [player_links::uuid_for("Dave")]);
}

// Dave is outside the guild, and the competition can close while the form is open.
#[test]
fn a_refused_sign_up_keeps_the_link_and_gives_the_reason_after_it() {
    let over = "This competition is over or was cancelled.";
    for (case, player, reason) in [
        ("outside", "Dave", "Only guild members can sign up."),
        ("over", "Bob", over),
    ] {
        let (mut world, place) = planned(&format!("link-refused-{case}"));
        if case == "over" {
            world.go_to(november(19, 2, 0));
        }
        world.handle(form(&place, player, 9));
        let uuid = player_links::uuid_for(player);
        let read = world.handle(fetched(Fetch::Player(uuid), &named(Some("alice"))));
        assert_eq!(
            *answered(&read),
            linked_and(player, reason, YELLOW),
            "{case}"
        );
        assert_eq!(signed_up(&world), [], "{case}");
        // The member has the link, so the next press has no button for one.
        let again = world.handle(join(&place, 9));
        assert_eq!(*answered(&again), refused_card(reason), "{case}");
    }
}

#[test]
fn a_competition_that_takes_no_sign_ups_offers_no_link() {
    let (mut world, place) = planned("link-closed");
    world.on_page(
        "competitions",
        "competitions:save",
        &["Spring Dig", "2023-11-20", "2023-11-22", "2023-11-20"],
    );
    let spring = world
        .stored()
        .into_iter()
        .find(|one| one.name == "Spring Dig");
    let spring = format!("competition:{}", spring.unwrap().id);
    world.go_to(november(19, 2, 0));
    let over = refused_card("This competition is over or was cancelled.");
    assert_eq!(*answered(&world.handle(join(&place, 9))), over);
    world.go_to(november(21, 2, 0));
    let text = "You need a linked Minecraft account to sign up. Run /link first.";
    assert_eq!(
        *answered(&world.handle(join(&spring, 9))),
        refused_card(text)
    );
}

#[test]
fn the_link_message_and_link_sign_nobody_up() {
    let (mut world, _) = planned("link-only");
    let command = world.handle(link_slash(9, "t1", &["Bob"]));
    assert_eq!(links_in(&command), None);
    let linked = world.handle(fetched(Fetch::Player(BOB), &named(Some("alice"))));
    assert_eq!(*answered(&linked), linked_card("**Bob**"));
    world.wait(5);
    let button = world.handle(press("link-message:link", 10));
    let Response::Modal { id: form, .. } = responses(&button)[0] else {
        panic!("{button:?}");
    };
    assert_eq!(form, "link-message:name");
    world.handle(super::link_message_form::form("Carl"));
    let linked = world.handle(fetched(Fetch::Player(CARL), &named(Some("alice"))));
    assert_eq!(*answered(&linked), linked_card("**Carl**"));
    assert_eq!(signed_up(&world), []);

    let (mut core, now) = connected_core_with(knows_steve_and(open_waitlist()));
    core.handle(link_slash(7, "t1", &["Steve"]), now);
    let linked = core.handle(fetched(Fetch::Player(STEVE), &named(Some("alice"))), now);
    assert_eq!(*answered(&linked), linked_card("**Steve**"));
    assert_eq!(queue_in(&linked), None);
}

// The waitlist without Steve's link, so member 7 can link him.
fn knows_steve_and((settings, kept): (Settings, Kept)) -> (Settings, Kept) {
    let links = vec![link(9, "Alex")];
    (settings, Kept { links, ..kept })
}

fn queue_in(actions: &[Action]) -> Option<Vec<NonZeroU64>> {
    actions.iter().find_map(|action| match action {
        Action::Save(Part::Waitlist(state)) => Some(state.queue.clone()),
        _ => None,
    })
}

// Member 7 links Steve from the waitlist. The actions are those after Hypixel's answer.
fn links_from_waitlist(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(form(WAITLIST, "Steve", 7), now);
    core.handle(fetched(Fetch::Player(STEVE), &named(Some("alice"))), now)
}

#[test]
fn a_press_on_the_waitlist_links_and_joins_in_one_go() {
    let (mut core, now) = connected_core_with(knows_steve_and(open_waitlist()));
    let refused = core.handle(press("waitlist:join", 7), now);
    assert_eq!(*answered(&refused), link_first(WAITLIST));
    let opened = core.handle(press("link-message:link:waitlist", 7), now);
    assert_eq!(responses(&opened), [&opens_form(WAITLIST)]);
    let linked = links_from_waitlist(&mut core, now);
    assert_eq!(*answered(&linked), linked_and("Steve", JOINED, GREEN));
    assert_eq!(queue_in(&linked), Some(vec![id(7)]));
}

#[test]
fn a_leave_without_a_link_keeps_its_answer() {
    let (mut core, now) = connected_core_with(knows_steve_and(open_waitlist()));
    let left = core.handle(press("waitlist:leave", 7), now);
    assert_eq!(
        *answered(&left),
        answer("Waitlist", "You are not on the waitlist.", RED)
    );
    let (mut world, place) = planned("leave-unlinked");
    let text = "You need a linked Minecraft account to sign up. Run /link first.";
    let left = world.handle(press(&format!("{place}:leave"), 9));
    assert_eq!(*answered(&left), refused_card(text));
}

// The level and the Coleweight place come after the link.
#[test]
fn the_sentence_about_the_link_starts_each_final_answer_of_the_waitlist() {
    let below = "You're level 180, and the guild asks for 200. Press Join again once you reach it. Hybridge can read your profile again <t:1700003602:R>.";
    for (experience, text, color, queued) in [
        (20_000, JOINED, GREEN, true),
        (18_000, below, YELLOW, false),
    ] {
        let (mut core, now) = connected_core_with(knows_steve_and(level_200()));
        let linked = links_from_waitlist(&mut core, now);
        assert_eq!(links_in(&linked).map(Vec::len), Some(2));
        let level = core.handle(fetched(profiles(STEVE), &profile(STEVE, experience)), now);
        assert_eq!(*answered(&level), linked_and("Steve", text, color));
        assert_eq!(queue_in(&level).is_some(), queued);
    }

    // After Leave during the read of the level.
    let (mut core, now) = connected_core_with(knows_steve_and(level_200()));
    links_from_waitlist(&mut core, now);
    let left = core.handle(press("waitlist:leave", 7), now);
    let edited = left.iter().find_map(|action| match action {
        Action::EditResponse { card, .. } => Some(card),
        _ => None,
    });
    assert_eq!(edited, Some(&linked_and("Steve", LEFT_FIRST, GREEN)));

    let missed = "You're at Coleweight place 5,001, and the guild asks for the top 5,000. Press Join again once you reach it.";
    for (place, text, color) in [(5_000, JOINED, GREEN), (5_001, missed, YELLOW)] {
        let (settings, kept) = knows_steve_and(open_waitlist());
        let settings = settings
            .with_coleweight(true)
            .with_max_coleweight_place(Some(5_000));
        let (mut core, now) = connected_core_with((settings, kept));
        links_from_waitlist(&mut core, now);
        let found = core.handle(fetched(coleweight(STEVE), &at_place(place)), now);
        assert_eq!(*answered(&found), linked_and("Steve", text, color));
    }
}

#[test]
fn a_waitlist_that_closed_meanwhile_keeps_the_link() {
    let (mut core, now) = ready_core_with(knows_steve_and(open_waitlist()));
    core.handle(form(WAITLIST, "Steve", 7), now);
    core.handle(
        member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(panel_press("set:joining.waitlist_channel", &[], "b3"), now);
    let read = core.handle(fetched(Fetch::Player(STEVE), &named(Some("alice"))), now);
    let closed = linked_and("Steve", "The waitlist is closed.", YELLOW);
    assert_eq!(*answered(&read), closed);
    assert!(links_in(&read).is_some());
}

// Only the guild's own chats take a code, whatever the member list shows of the player yet.
#[test]
fn a_code_from_the_waitlist_links_a_member_who_is_in_the_guild_already() {
    for listed in [true, false] {
        let (settings, kept) = knows_steve_and(open_waitlist());
        let (mut core, mut now) = ready_core_with((settings.with_lookups(false), kept));
        if listed {
            now = read_list(&mut core, ranked_guild(), now);
        }
        let given = core.handle(press("link-message:link:waitlist", 7), now);
        let card = answered(&given);
        let code = code_in(card);
        if !listed {
            assert_eq!(*card, code_after(no_reason(), &code).card());
        }
        let typed = format!("Guild > [VIP] Steve [Member]: !link {code}");
        let linked = core.handle(line(&typed), now);
        let text = "You are already in the guild.";
        assert_eq!(*answered(&linked), linked_and("Steve", text, YELLOW));
        assert_eq!(queue_in(&linked), None, "{listed}");
        assert!(links_in(&linked).is_some());
    }
}
