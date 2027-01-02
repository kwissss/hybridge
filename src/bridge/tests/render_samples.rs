// Cards and panel pages as the core makes them, for the render tests of the Discord adapter in
// src/discord/render_tests.rs.
use super::board_heads::emojis_of;
use super::competition_full_standings::{ended_with, pressed, result_of};
use super::grey_card_buttons::{KICKER_ROLE, account_an_officer, card_picked};
use super::link_members::{each_source, page_core, press};
use super::logout::admin_slash;
use super::marks::list_marks;
use super::member_card::page_open_with;
use super::member_list::{full_guild, full_guild_core};
use super::motd::{after, answer_steps, feed, motd_list, submit};
use super::nickname_previews::{edit_of, nickname_core, read_answered, turn_on};
use super::panel::{open, panel_press};
use super::panel_lists::{members_list, purge_list};
use super::player_links::uuid_for;
use super::*;

// A fresh install with the setup marks uploaded, a login link, and no guild channel, which an
// admin picks on the checklist, and no log channel, which the Recommended list offers.
pub(crate) fn setup_checklist() -> Panel {
    let mut core = core_from(
        settings()
            .with_guild_channel(None)
            .with_log_channel(None)
            .with_version("0.1.4"),
    );
    let now = Instant::now();
    list_marks(&mut core, now);
    core.handle(
        Event::LoginPrompt("https://www.microsoft.com/link?otc=ABCD1234".into()),
        now,
    );
    open(&mut core, now)
}

// Bob's card for a viewer whose role may only kick, while the bridge account is an Officer under
// Bob, so every button is grey with both reasons under them.
pub(crate) fn member_card_with_grey_buttons() -> Panel {
    let kicker = RolePermissions {
        role: NonZeroU64::new(KICKER_ROLE).unwrap(),
        commands: vec!["kick".into()],
        turned_off: Vec::new(),
        rank_ceiling: None,
    };
    let (mut core, later) = page_open_with(Vec::new(), vec![kicker]);
    let later = account_an_officer(&mut core, later);
    card_picked(&mut core, BOB.as_str(), &[KICKER_ROLE], later)
}

// The first page of a member list of 30, which shows 20 rows and the paging buttons.
pub(crate) fn paged_member_list() -> Panel {
    members_list(30).2
}

// The second page of a purge list of 60 with two of its members spared, so it has the menu, both
// paging buttons, and the Kick button.
pub(crate) fn purge_review() -> Panel {
    let (mut core, now, _) = purge_list(60);
    core.handle(panel_press("purge:next", &[], "b2"), now);
    let spared = [21, 40].map(|n| format!("{n:032x}"));
    let picks = [spared[0].as_str(), spared[1].as_str()];
    let actions = core.handle(panel_press("purge:spare:2", &picks, "b3"), now);
    super::panel::panel_of(&actions).clone()
}

// The preview of nickname sync, with one member to rename and the grey lines of those left out.
pub(crate) fn nickname_preview() -> Panel {
    let (mut core, now) = nickname_core();
    turn_on(&mut core, now);
    edit_of(&core.handle(read_answered(), now)).clone()
}

// The Link members page with a suggestion from each source and a member with none.
pub(crate) fn link_members_page() -> Panel {
    let (mut core, now) = page_core(&each_source());
    super::panel::panel_of(&press(&mut core, "list", &[], now)).clone()
}

// The review card of a member whose Hypixel profile names a server member.
pub(crate) fn link_review_card() -> Panel {
    let (mut core, now) = page_core(&each_source());
    press(&mut core, "review", &[], now);
    super::panel::panel_of(&press(&mut core, "skip", &[], now)).clone()
}

// The question of /logout, with its Log out and Cancel buttons.
pub(crate) fn logout_confirmation() -> Card {
    let (mut core, now) = ready_core();
    core.handle(account_login("Bridgy"), now);
    match core.handle(admin_slash("logout", "t1"), now).remove(0) {
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        } => card,
        other => panic!("{other:?}"),
    }
}

// /list for a full guild of names that escape their underscores, which shows every name close to
// Discord's limit of text.
pub(crate) fn long_member_list() -> Card {
    let (names, list) = full_guild(|index| format!("{}{index:04}", "_".repeat(12)));
    let (mut core, later) = full_guild_core(&names, list);
    match core.handle(slash("list", 9, "t1"), later).remove(0) {
        Action::Respond {
            response: Response::Card(card),
            ..
        } => card,
        other => panic!("{other:?}"),
    }
}

// A competition that everyone in a full guild signed up for, with the head of each of them.
fn full_competition() -> (Core, Instant) {
    let (mut core, now) = ended_with(125);
    let heads: Vec<(PlayerUuid, u64)> = (1..=125)
        .map(|index| (uuid_for(&format!("Player{index:03}")), index))
        .collect();
    for event in emojis_of(&heads) {
        core.handle(event, now);
    }
    (core, now)
}

pub(crate) fn full_competition_result() -> Card {
    let (mut core, now) = full_competition();
    result_of(&mut core, now)
}

// The page of its full standings with the place of the member who pressed the button.
pub(crate) fn full_standings_page() -> Card {
    let (mut core, now) = full_competition();
    pressed(&mut core, "standings:1", 7, now)
}

// /top week for a guild of 13, which ends in a count of the rest and the age of the guild data.
pub(crate) fn top_week() -> Card {
    super::top_week::full_top()
}

// /nextrank with two open conditions and one met.
pub(crate) fn next_rank() -> Card {
    super::next_ranks::open_and_met_card()
}

// Steve's join request for the officers, with his head, his SkyBlock progress, and the Accept
// button.
pub(crate) fn join_request() -> Card {
    requested().0
}

// The same card once the request expired, with the Invite button in place of Accept.
pub(crate) fn expired_join_request() -> Card {
    ended_request(|core, now| core.handle(Event::Tick, now + Duration::from_secs(300)))
}

// The same card after an officer pressed Deny.
pub(crate) fn denied_join_request() -> Card {
    let deny = super::denied_requests::deny(super::join_requests::CARD);
    ended_request(|core, now| core.handle(deny, now))
}

// The invitation of the bridge account with the inviter's head, and the same card once it expired.
pub(crate) fn invitation() -> Card {
    super::invitation_cards::open_and_expired().0
}

pub(crate) fn expired_invitation() -> Card {
    super::invitation_cards::open_and_expired().1
}

fn ended_request(end: impl FnOnce(&mut Core, Instant) -> Vec<Action>) -> Card {
    let (_, mut core, now) = requested();
    end(&mut core, now)
        .into_iter()
        .find_map(|action| match action {
            Action::EditMessage { card, .. } => Some(card),
            _ => None,
        })
        .expect("the edit of the join request card")
}

// The entry about the longest MOTD that changes to another one, until Hypixel refuses the last line
// with a long reply. `fill` is a character of each line.
pub(crate) fn longest_motd_entry(fill: &str) -> Card {
    let lines = |start: &str| -> Vec<String> {
        (1..=9)
            .map(|number| format!("{start}{number}{}", fill.repeat(242 - start.len() - 1)))
            .collect()
    };
    let (old, new) = (lines("Old"), lines("New"));
    let listed: Vec<&str> = old.iter().map(String::as_str).collect();
    let (mut core, now) = settled_core();
    submit(&mut core, &listed, &new.join("\n"), now);
    feed(&mut core, &motd_list(&listed), after(now, 1));
    let mut replies: Vec<String> = (new[..8].iter().zip(1..))
        .map(|(line, number)| format!("Set line #{number} to '{line}'!"))
        .collect();
    replies.push("The Guild MOTD can only be 9 lines! ".repeat(7));
    let replies: Vec<&str> = replies.iter().map(String::as_str).collect();
    let (sent, actions) = answer_steps(&mut core, &replies, after(now, 1));
    assert_eq!(sent.len(), 9);
    audit_card(actions)
}

// The entry about 25 admin roles that change to 25 others, as many as Discord's menu takes.
pub(crate) fn longest_setting_entry() -> Card {
    let ids = |start: u64| -> Vec<String> {
        (start..start + 25)
            .map(|id| (1_300_000_000_000_000_000 + id).to_string())
            .collect()
    };
    let (mut core, now) = settled_core();
    open(&mut core, now);
    let mut last = Vec::new();
    for (roles, token) in [(ids(0), "b1"), (ids(100), "b2")] {
        let roles: Vec<&str> = roles.iter().map(String::as_str).collect();
        last = core.handle(panel_press("set:discord.join_roles", &roles, token), now);
    }
    audit_card(last)
}

fn audit_card(actions: Vec<Action>) -> Card {
    actions
        .into_iter()
        .find_map(|action| match action {
            Action::Audit { card, .. } => Some(card),
            _ => None,
        })
        .expect("an entry")
}

fn requested() -> (Card, Core, Instant) {
    let (mut core, now) = connected_core();
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    super::auto_accept::steve_requests(&mut core, now);
    let profiles = super::skyblock_lookups::HYPIXEL_MEMBER_PROFILES
        .replace(POLARBLUNK.as_str(), STEVE.as_str());
    let actions = core.handle(fetched(Fetch::Profiles(STEVE), &profiles), now);
    core.handle(posted(&actions, Some(super::join_requests::CARD)), now);
    let card = actions
        .into_iter()
        .find_map(|action| match action {
            Action::Post {
                post: Post::Card { card, .. },
                ..
            } => Some(card),
            _ => None,
        })
        .expect("a join request card");
    (card, core, now)
}

// The DM of an offer to Steve, and then the DM after the offer expired.
pub(crate) fn offer_dms() -> (Card, Card) {
    let (mut core, now, dm) = super::offers::core_with_offer_dm();
    core.handle(posted(&dm, Some(super::offers::dm_ref())), now);
    let offer = dm.into_iter().find_map(|action| match action {
        Action::Post {
            post: Post::Dm { card, .. },
            ..
        } => Some(card),
        _ => None,
    });
    let expired = core.handle(Event::Tick, now + super::offers::DAY);
    let expired = expired.into_iter().find_map(|action| match action {
        Action::EditMessage { message, card, .. } if message == super::offers::dm_ref() => {
            Some(card)
        }
        _ => None,
    });
    (offer.unwrap(), expired.unwrap())
}

// The officers' card after the daily rank check, and the direct messages before and after a member
// loses a rank.
pub(crate) fn rank_check() -> [Card; 3] {
    super::rank_check_looks::samples()
}

pub(crate) fn notice_dms() -> [Card; 3] {
    super::notice_dms::samples()
}

pub(crate) fn inactivity_cards() -> [Card; 3] {
    super::still_away::samples()
}
