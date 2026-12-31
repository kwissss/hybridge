// A ban while no admin confirmed the other guild.
use super::old_name_roles::NOTHING;
use super::other_guild::{CONFIRM, World, list_of_guild, moved, other_guild, press, sent};
use super::other_guild_commands::{MUST_CONFIRM, answers, checked, runs};
use super::*;

fn ban_cards(actions: &[Action]) -> Vec<String> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Post {
                post: Post::Card { card, .. },
                ..
            } if (card.buttons.iter()).any(|button| button.id.starts_with("ban-kick:")) => {
                Some(card_text(card))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_ban_before_the_confirmation_says_that_it_counts_and_asks_about_the_kick_later() {
    let with_steve = || list_of_guild("MyGuild", &["Carl", "Dave", "Steve"]);
    for (case, list, asks) in [
        ("in both guilds", with_steve(), true),
        ("only in the old guild", other_guild(), false),
    ] {
        let mut world = World::new("other-guild-late-ban-card");
        moved(&mut world);
        let actions = runs(&mut world, "ban", &["Steve", "griefing"]);
        assert_eq!(
            answers(&actions),
            [format!(
                "Banned **Steve**. Reason: griefing\nNo kick yet. {MUST_CONFIRM}"
            )],
            "{case}"
        );
        assert_eq!(sent(&actions), NOTHING, "{case}");
        assert_eq!(world.store.kept(wall(2)).unwrap().bans.len(), 1, "{case}");
        assert_eq!(ban_cards(&actions), Vec::<String>::new(), "{case}");
        world.handle(press(CONFIRM, ADMIN_ROLE));
        let actions = world.list(list);
        let card = "**Steve** is banned but still in the guild.\nBanned by <@5>. Reason: griefing";
        assert_eq!(
            ban_cards(&actions),
            Vec::from_iter(asks.then_some(card)),
            "{case}"
        );
    }
}

// The question about the kick was open when the bridge account moved.
#[test]
fn a_kick_of_a_ban_that_the_move_stops_is_asked_about_later() {
    let mut world = World::new("other-guild-ban-question");
    runs(&mut world, "ban", &["Steve", "griefing"]);
    moved(&mut world);
    let actions = checked(&mut world, "Steve");
    assert_eq!(answers(&actions), [MUST_CONFIRM]);
    assert_eq!(sent(&actions), NOTHING);
    assert_eq!(ban_cards(&actions), Vec::<String>::new());
    // The account goes back instead.
    world.line(super::account_leaves::LEFT);
    let mut actions = world.line(ACCOUNT_JOINED);
    actions.extend(world.list(super::members_page::four_members()));
    assert_eq!(ban_cards(&actions).len(), 1, "{actions:?}");
}
