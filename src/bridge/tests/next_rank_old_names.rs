// Steve renamed and has not logged in to Hypixel since, so the member list and guild chat still show
// the old name, which no player has at Mojang.
use super::auto_rank_runs::logged_in_with;
use super::auto_ranks::rule;
use super::chat_uuids::line_from;
use super::members_page::fetches;
use super::name_changes::members_with_dots;
use super::next_ranks::{answer_card, asked, member_start, start};
use super::*;

// The list shows Steve as OldSteve, the bridge has this name of him, and Bob is in no list.
pub(super) fn list_shows_old_steve(name: &str) -> (Core, Instant) {
    let rules = vec![member_start(), rule("Elite", None, None, Some(200))];
    let (settings, kept) = start(rules);
    let names = [(STEVE, name, 1_699_000_000), (BOB, "Bob", 1_699_000_000)];
    let player_names = seen_members(&names).player_names;
    let kept = Kept {
        player_names,
        ..kept
    };
    let list = members_with_dots(&["OldSteve"], true);
    let (mut core, now, mut actions) = logged_in_with((settings, kept), &GUILD_MASTER, list);
    actions.extend(core.handle(Event::Tick, now));
    for fetch in fetches(&actions) {
        if let Fetch::UuidOfName(name) = fetch {
            core.handle(no_player(name), now);
        }
    }
    (core, now)
}

pub(super) fn cannot_tell(name: &str) -> String {
    format!(
        "Hybridge can't tell yet whether {name} is in the guild. Try again after their next login to Hypixel."
    )
}

#[test]
fn a_member_behind_an_old_name_learns_that_the_bridge_cannot_tell() {
    let (mut core, now) = list_shows_old_steve("NewSteve");
    let own = line_from(STEVE, "Guild > [VIP] OldSteve [Member]: !nextrank");
    let actions = core.handle(own, now);
    let sent = sends_over_time(&mut core, actions, now);
    assert!(sent.contains(&gc(&cannot_tell("OldSteve"))), "{sent:?}");
    let (mut core, now) = list_shows_old_steve("NewSteve");
    let card = answer_card(core.handle(asked("NewSteve"), now));
    let text = format!("❌ {}", cannot_tell("**NewSteve**"));
    assert_eq!(whole_text(&card), text);
}

#[test]
fn a_player_outside_the_guild_is_outside_while_the_list_has_no_old_name() {
    let (mut core, now) = list_shows_old_steve("OldSteve");
    let card = answer_card(core.handle(asked("Bob"), now));
    assert_eq!(whole_text(&card), "❌ **Bob** isn't in the guild.");
    let actions = core.handle(line("Guild > [VIP] OldSteve [Member]: !nextrank Bob"), now);
    let sent = sends_over_time(&mut core, actions, now);
    assert!(sent.contains(&gc("Bob isn't in the guild.")), "{sent:?}");
}
