// The button Unlink under the answer about an auto-link at a press on Join.
use super::accounts::forcelink;
use super::auto_link_on_join::{
    BOB_LINKED, BOBS, joins, link_of_9, linked_card, planned, planned_with, signed_up,
};
use super::coleweight_rounds::leaderboards_on;
use super::competition_world::{World, november};
use super::guild_keys::sent;
use super::link_and_sign_up::{answered, link_first};
use super::player_links::{named, press};
use super::*;

const NO_LINK: &str = "✅\u{2002}You are no longer linked to **Bob**";

// Member 9 presses Join and gets the link to Bob. The ID of the button that undoes it.
fn linked(world: &mut World, place: &str) -> String {
    world.handle(joins(place, "bob", "Bob"));
    let read = world.handle(fetched(BOBS, &named(Some("bob"))));
    assert_eq!(link_of_9(world), Some(BOB));
    answered(&read).buttons[0].id.clone()
}

// The card in place of the one with the button.
fn undone(world: &mut World, undo: &str) -> Card {
    let actions = world.handle(press(undo, 9));
    let card = actions.iter().find_map(|action| match action {
        Action::Respond {
            response: Response::UpdateCard(card),
            ..
        } => Some(card.clone()),
        _ => None,
    });
    card.unwrap_or_else(|| panic!("{actions:?}"))
}

#[test]
fn unlink_takes_the_link_and_the_sign_up_back_also_after_a_restart() {
    for restart in [false, true] {
        let (mut world, place) = planned(&format!("undo-restart-{restart}"));
        let undo = linked(&mut world, &place);
        assert_eq!(signed_up(&world), [BOB]);
        if restart {
            world.start_again();
            world.wait(5);
        }
        let text = format!("{NO_LINK}, and **Bob** is no longer signed up for **Winter Rush**.");
        assert_eq!(undone(&mut world, &undo), untitled(&text, RED));
        assert_eq!(link_of_9(&world), None);
        assert_eq!(signed_up(&world), []);
    }
}

// The bridge still keeps the profile, which names the member.
#[test]
fn a_press_after_unlink_gives_the_button_until_the_next_restart() {
    let (mut world, place) = planned("undo-next-press");
    let undo = linked(&mut world, &place);
    undone(&mut world, &undo);
    world.wait(10);
    let again = world.handle(joins(&place, "bob", "Bob"));
    assert_eq!(*answered(&again), link_first(&place));
    assert_eq!(link_of_9(&world), None);
    world.start_again();
    world.wait(5);
    assert_eq!(sent(&world.handle(joins(&place, "bob", "Bob"))).len(), 1);
}

#[test]
fn unlink_keeps_a_sign_up_from_before_the_press() {
    let (mut world, place) = planned("undo-earlier");
    world.in_game("Bob", "!comp join");
    world.handle(joins(&place, "bob", "Bob"));
    let read = world.handle(fetched(BOBS, &named(Some("bob"))));
    let text = format!("{BOB_LINKED} **Bob** is already signed up for **Winter Rush**.");
    let card = linked_card(&text, GREEN, BOB.as_str());
    assert_eq!(*answered(&read), card);
    let after = undone(&mut world, &card.buttons[0].id);
    assert_eq!(after, untitled(&format!("{NO_LINK}."), RED));
    assert_eq!(link_of_9(&world), None);
    assert_eq!(signed_up(&world), [BOB]);
}

#[test]
fn after_sign_ups_closed_the_player_stays_signed_up() {
    let (mut world, place) = planned_with("undo-closed", leaderboards_on(), "2023-11-16");
    let undo = linked(&mut world, &place);
    world.go_to(november(17, 1, 0));
    let text = format!(
        "{NO_LINK}. **Bob** stays signed up for **Winter Rush**, because sign-ups are closed. An admin can remove them."
    );
    assert_eq!(undone(&mut world, &undo), untitled(&text, RED));
    assert_eq!(link_of_9(&world), None);
    assert_eq!(signed_up(&world), [BOB]);
}

#[test]
fn without_a_sign_up_to_take_back_only_the_link_goes() {
    for case in ["left", "over", "cancelled"] {
        let (mut world, place) = planned(&format!("undo-{case}"));
        let undo = linked(&mut world, &place);
        match case {
            "left" => {
                world.in_game("Bob", "!comp leave");
            }
            "over" => world.go_to(november(19, 2, 0)),
            _ => {
                let competition = place.strip_prefix("competition:").unwrap();
                world.on_page(
                    "competitions",
                    &format!("competitions:cancel:{competition}"),
                    &[],
                );
                world.on_page(
                    "competitions",
                    &format!("competitions:cancelled:{competition}"),
                    &[],
                );
                assert_eq!(world.stored(), []);
            }
        }
        let after = undone(&mut world, &undo);
        assert_eq!(after, untitled(&format!("{NO_LINK}."), RED), "{case}");
        assert_eq!(link_of_9(&world), None, "{case}");
    }
}

#[test]
fn unlink_changes_nothing_once_the_link_is_another_one_or_gone() {
    let (mut world, place) = planned("undo-changed");
    let undo = linked(&mut world, &place);
    world.handle(forcelink(3, &[ADMIN_ROLE], "9", "Carl"));
    let changed = "Your link changed. You're linked to Carl now. Run /unlink to remove it.";
    assert_eq!(undone(&mut world, &undo), refused_card(changed));
    assert_eq!(link_of_9(&world), Some(CARL));
    assert_eq!(signed_up(&world), [BOB]);

    world.handle(press("unlink", 9));
    let gone = "You aren't linked anymore. Run /link to link your account.";
    assert_eq!(undone(&mut world, &undo), refused_card(gone));
    assert_eq!(signed_up(&world), [BOB]);
}
