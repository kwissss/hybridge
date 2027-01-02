// A ban that a second officer approves, and the card with the Kick button that follows it.
use super::approvals::{REQUEST, SECOND_OFFICER, posted_request, press_by, with_approval};
use super::ban_cards::{ban_card_at, edits, posts};
use super::moderation::{officer_slash, press};
use super::other_guild::{CONFIRM, World, list_of_guild, moved};
use super::*;

fn approve(token: &str) -> Event {
    press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, token)
}

// The heading and the buttons of each card that the actions post or edit.
fn cards(actions: &[Action]) -> Vec<(String, Vec<&'static str>)> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Post {
                post: Post::Card { card, .. },
                ..
            }
            | Action::EditMessage { card, .. } => Some(card),
            _ => None,
        })
        .map(|card| {
            let heading = card.sections[0].lines().next().unwrap_or_default();
            let buttons = card.buttons.iter().map(|button| button.label);
            (heading.into(), buttons.collect())
        })
        .collect()
}

fn record() -> (String, Vec<&'static str>) {
    ("### Hybridge banned Steve from the guild".into(), vec![])
}

fn kick_card() -> (String, Vec<&'static str>) {
    (
        "### Steve is banned but still in the guild".into(),
        vec!["Kick"],
    )
}

#[test]
fn an_approved_ban_of_a_member_asks_nothing_and_posts_one_kick_card() {
    let (mut core, now) = ranked_core_with((with_approval(), ranked_kept()));
    let asked = core.handle(officer_slash("ban", &["Steve", "griefing"], "t1"), now);
    posted_request(&mut core, &asked, now);
    let approved = core.handle(approve("b9"), now);
    assert_eq!(cards(&approved), [record(), kick_card()]);
    assert_eq!(posts(approved), [ban_card_at(3)]);
    let later = core.handle(Event::Tick, now + Duration::from_secs(61));
    assert_eq!(cards(&later), []);

    // The button runs /kick for whoever presses it.
    let asks = core.handle(press(&format!("ban-kick:{STEVE}"), "b1"), now);
    let question = "Do you want to kick **Steve** from the guild?\n**Reason** · griefing";
    assert!(
        matches!(
            &asks[..],
            [Action::Respond { response: Response::PrivateCard(card), .. }]
                if card.sections == [question]
        ),
        "{asks:?}"
    );
}

#[test]
fn an_approved_ban_of_a_player_who_left_posts_no_kick_card() {
    let (mut core, now) = ranked_core_with((with_approval(), ranked_kept()));
    let asked = core.handle(officer_slash("ban", &["Steve", "griefing"], "t1"), now);
    posted_request(&mut core, &asked, now);
    core.handle(line("[VIP] Steve left the guild!"), now);
    let mut approved = core.handle(approve("b9"), now);
    approved.extend(core.handle(Event::Tick, now + Duration::from_secs(61)));
    assert_eq!(cards(&approved), [record()]);
    assert_eq!(edits(approved).len(), 1);
}

// An officer's ban of Steve waits for a second officer in a guild whose list came.
fn ban_waits(name: &str) -> World {
    let ceiling = Part::RolePermissions(ranked_kept().role_permissions);
    let mut world = World::keeping(with_approval(), vec![ceiling], name);
    let asked = world.handle(officer_slash("ban", &["Steve", "griefing"], "t1"));
    let named = posted(&asked, Some(REQUEST));
    world.handle(named);
    world
}

fn guild_with_steve() -> Vec<Event> {
    list_of_guild("Quiet Harbor Lanterns", &["Steve", "Alex", "Bob"])
}

#[test]
fn the_kick_card_of_an_approved_ban_waits_for_the_member_list() {
    for restarts in [false, true] {
        let mut world = ban_waits(&format!("approved-ban-list-{restarts}"));
        world.reconnect();
        let approved = world.handle(approve("b9"));
        assert_eq!(cards(&approved), [record()], "{restarts}");
        if restarts {
            world = world.restart();
        }
        let listed = world.list(guild_with_steve());
        assert_eq!(cards(&listed), [kick_card()], "{restarts}");
        assert_eq!(cards(&world.wait(61)), [], "{restarts}");
    }
}

#[test]
fn the_kick_card_of_an_approved_ban_waits_while_the_bridge_cannot_change_the_guild() {
    for (case, members, asks) in [
        ("in both guilds", &["Carl", "Dave", "Steve"][..], true),
        ("only in the old guild", &["Carl", "Dave"], false),
    ] {
        let mut world = ban_waits("approved-ban-other-guild");
        moved(&mut world);
        let mut approved = world.handle(approve("b9"));
        approved.extend(world.wait(61));
        assert_eq!(cards(&approved), [record()], "{case}");
        world.handle(super::other_guild::press(CONFIRM, ADMIN_ROLE));
        let listed = world.list(list_of_guild("MyGuild", members));
        assert_eq!(
            cards(&listed),
            Vec::from_iter(asks.then(kick_card)),
            "{case}"
        );
    }
}

#[test]
fn a_kick_card_of_an_approved_ban_that_discord_refused_comes_again_after_an_hour() {
    let hour = Duration::from_secs(3600);
    for (case, answer, again) in [
        ("refused", PostOutcome::Failed, vec![ban_card_at(3)]),
        ("without an ID", PostOutcome::WithoutId, vec![]),
    ] {
        let (mut core, now) = ranked_core_with((with_approval(), ranked_kept()));
        let asked = core.handle(officer_slash("ban", &["Steve", "griefing"], "t1"), now);
        posted_request(&mut core, &asked, now);
        let approved = core.handle(approve("b9"), now);
        let answer = match answer {
            PostOutcome::WithoutId => Event::PostedWithoutId(tag_of(&approved)),
            _ => posted(&approved, None),
        };
        assert_eq!(posts(core.handle(answer, now)), [], "{case}");
        let early = core.handle(Event::Tick, now + hour - Duration::from_secs(1));
        assert_eq!(posts(early), [], "{case}");
        assert_eq!(posts(core.handle(Event::Tick, now + hour)), again, "{case}");
        let later = core.handle(Event::Tick, now + hour + Duration::from_secs(1));
        assert_eq!(posts(later), [], "{case}");
    }
}

#[test]
fn a_refused_kick_card_does_not_come_again_after_the_player_left() {
    let (mut core, now) = ranked_core_with((with_approval(), ranked_kept()));
    let asked = core.handle(officer_slash("ban", &["Steve", "griefing"], "t1"), now);
    posted_request(&mut core, &asked, now);
    let approved = core.handle(approve("b9"), now);
    core.handle(posted(&approved, None), now);
    core.handle(line("[VIP] Steve left the guild!"), now);
    let later = core.handle(Event::Tick, now + Duration::from_secs(3601));
    assert_eq!(posts(later), []);
}
