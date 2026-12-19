use super::auto_rank_runs::on;
use super::auto_ranks::rule;
use super::*;

const OUTSIDE_GUILD: &str = "You must be in a guild to use this command!";

// From research of Hypixel's join notification, not captured, with the bridge account as the
// player.
const JOINED: &str = "[VIP+] KRISTIAAAAAAAAAN joined the guild!";

// The bridge account's online line was refused, so the bridge knows it is in no guild. A rule
// asks for a SkyBlock level, which a new member's join would fetch.
fn outside_core() -> (Core, Instant) {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let (mut core, now) = ready_core_with(on(rules));
    core.handle(line(OUTSIDE_GUILD), now);
    (core, now)
}

#[test]
fn the_accounts_own_join_posts_no_join_card_keeps_no_join_date_and_fetches_no_level() {
    let (mut core, now) = outside_core();
    let actions = core.handle(line(JOINED), now);
    let unwanted: Vec<&Action> = actions
        .iter()
        .filter(|action| {
            matches!(
                action,
                Action::PostCard { .. } | Action::Post { .. } | Action::Save(_) | Action::Fetch(_)
            )
        })
        .collect();
    assert_eq!(unwanted, Vec::<&Action>::new());
}
