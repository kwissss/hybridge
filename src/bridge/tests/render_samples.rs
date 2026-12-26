// Cards and panel pages as the core makes them, for the render tests of the Discord adapter in
// src/discord/render_tests.rs.
use super::auto_links::{directory_knows, uuid_for};
use super::link_members::{each_source, page_core, press};
use super::logout::admin_slash;
use super::marks::list_marks;
use super::member_card::{KICKER_ROLE, account_an_officer, card_picked, page_open_with};
use super::member_list::{full_guild, full_guild_core};
use super::nickname_previews::{edit_of, nickname_core, read_answered, turn_on};
use super::panel::{open, panel_press};
use super::panel_lists::{members_list, purge_list};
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

// The question of /logout, with its Confirm and Cancel buttons.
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

// /list for a full guild of names that escape their underscores, which ends in a count of the
// rest close to Discord's limit of text.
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

// The result of a competition that everyone in a full guild signed up for, with names of 16
// characters.
pub(crate) fn full_competition_result() -> Card {
    let names: Vec<String> = (1..=125).map(|n| format!("TestPlayerNo{n:04}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let first = wall(0) - Duration::from_secs(3 * 86_400);
    let result = Competition {
        id: 1,
        name: "Winter Rush".into(),
        first,
        last: first + Duration::from_secs(86_400),
        first_set: first,
        stage: Stage::Ended,
        sign_ups: names.iter().map(|name| uuid_for(name)).collect(),
        card: None,
        post_due: false,
        line_due: None,
        standings: (names.iter().map(|name| (uuid_for(name), 1_234.56))).collect(),
        unread: 0,
    };
    let (mut core, now) = settled_core_with((
        super::coleweight_rounds::leaderboards_on(),
        Kept {
            competitions: vec![result],
            player_names: directory_knows(&names),
            ..Kept::default()
        },
    ));
    match core.handle(slash("competition", 9, "t1"), now).remove(0) {
        Action::Respond {
            response: Response::Card(card),
            ..
        } => card,
        other => panic!("{other:?}"),
    }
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
    let (_, mut core, now) = requested();
    let expired = core.handle(Event::Tick, now + Duration::from_secs(300));
    expired
        .into_iter()
        .find_map(|action| match action {
            Action::EditMessage { card, .. } => Some(card),
            _ => None,
        })
        .expect("the edit of the join request card")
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
