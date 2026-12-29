// The one read of the Hypixel profile of a player who joins the guild, while auto-link is on.
use super::bans::ban;
use super::guild_key_refusals::{OUTSIDE, refused};
use super::guild_keys::{APPLICATION, GUILD, keys, sent};
use super::link_members::guild_list;
use super::members_page::feed;
use super::panel::panel_press;
use super::player_links::{directory_knows, link, mojang, named};
use super::*;

pub(super) const HOUR: u64 = 3600;
pub(super) const DAY: u64 = 24 * HOUR;

pub(super) fn auto_link() -> Settings {
    settings().with_auto_link(true)
}

// The directory knows Steve and Alex, so their joins wait for no name.
pub(super) fn known() -> Kept {
    Kept {
        player_names: directory_knows(&["Steve", "Alex", "Quill"]),
        ..Kept::default()
    }
}

pub(super) struct World {
    pub(super) core: Core,
    pub(super) now: Instant,
}

impl World {
    // Both connections are up, the bot can sync roles, and no member list came yet.
    pub(super) fn unlisted(start: impl Start) -> Self {
        let (mut core, now) = core_with_bot_access(start);
        core.handle(Event::Connected(Side::Discord), now);
        core.handle(account_login("TIDEWATERRRRRRRR"), now);
        Self { core, now }
    }

    // Only Quill is in the guild, beside the bridge account.
    pub(super) fn new(start: impl Start) -> Self {
        let mut world = Self::unlisted(start);
        world.lists(&["Quill"]);
        world
    }

    pub(super) fn handle(&mut self, event: Event) -> Vec<Action> {
        self.core.handle(event, self.now)
    }

    pub(super) fn lists(&mut self, players: &[&str]) -> Vec<Action> {
        feed(&mut self.core, guild_list(players), self.now)
    }

    pub(super) fn joins(&mut self, player: &str) -> Vec<Action> {
        self.handle(line(&format!("[VIP] {player} joined the guild!")))
    }

    pub(super) fn leaves(&mut self, player: &str) -> Vec<Action> {
        self.handle(line(&format!("[VIP] {player} left the guild!")))
    }

    // The profile of the player names this Discord account.
    pub(super) fn profile(&mut self, uuid: PlayerUuid, discord: Option<&str>) -> Vec<Action> {
        self.handle(fetched(Fetch::Player(uuid), &named(discord)))
    }

    pub(super) fn passes(&mut self, seconds: u64) -> Vec<Action> {
        const STEP: u64 = 600;
        let mut actions = Vec::new();
        for passed in (0..seconds).step_by(STEP as usize) {
            self.now += Duration::from_secs(STEP.min(seconds - passed));
            actions.extend(self.handle(Event::Tick));
        }
        actions
    }

    pub(super) fn switch(&mut self) -> Vec<Action> {
        super::panel::open(&mut self.core, self.now);
        self.handle(panel_press("area:roles", &[], "b1"));
        self.handle(panel_press("toggle:discord.auto_link", &[], "b2"))
    }
}

fn steves_profile() -> Vec<(Fetch, HypixelKey)> {
    vec![(Fetch::Player(STEVE), APPLICATION)]
}

fn failed(fetch: Fetch) -> Event {
    fetched_with_limit(fetch, 500, "", None)
}

#[test]
fn a_join_sends_one_profile_read_also_when_it_fails() {
    for answer in [
        failed(Fetch::Player(STEVE)),
        fetched(Fetch::Player(STEVE), &named(None)),
    ] {
        let mut world = World::new((auto_link(), known()));
        assert_eq!(sent(&world.joins("Steve")), steves_profile());
        let mut later = world.handle(answer);
        later.extend(world.passes(2 * DAY));
        assert_eq!(sent(&later), []);
    }
}

#[test]
fn a_join_sends_no_read_while_the_setting_is_off_as_it_is_by_default() {
    let mut world = World::new(known());
    let mut actions = world.joins("Steve");
    actions.extend(world.passes(HOUR));
    assert_eq!(sent(&actions), []);
}

#[test]
fn the_application_key_asks_again_when_hypixel_refuses_the_guild_key_for_the_player() {
    let mut world = World::new((keys(true, true).with_auto_link(true), known()));
    let steve = |key| vec![(Fetch::Player(STEVE), key)];
    assert_eq!(sent(&world.joins("Steve")), steve(GUILD));
    let again = world.handle(refused(Fetch::Player(STEVE), OUTSIDE));
    assert_eq!(sent(&again), steve(APPLICATION));
    let mut later = world.handle(refused(Fetch::Player(STEVE), OUTSIDE));
    later.extend(world.passes(DAY));
    assert_eq!(sent(&later), []);
}

#[test]
fn a_read_goes_out_once_mojang_names_the_player() {
    let mut world = World::new(auto_link());
    assert_eq!(sent(&world.joins("Steve")), []);
    assert_eq!(sent(&world.handle(mojang("Steve"))), steves_profile());
}

#[test]
fn only_a_join_that_a_link_can_follow_sends_a_read() {
    let cases = [
        ("no Hypixel key", auto_link().with_lookups(false), known()),
        (
            "a link",
            auto_link(),
            Kept {
                links: vec![link(9, "Steve")],
                ..known()
            },
        ),
        (
            "a ban",
            auto_link(),
            Kept {
                bans: vec![ban("griefing", None)],
                ..known()
            },
        ),
    ];
    for (case, settings, kept) in cases {
        let mut world = World::new((settings, kept));
        let mut actions = world.joins("Steve");
        actions.extend(world.passes(HOUR));
        assert_eq!(sent(&actions), [], "{case}");
    }
}

// The line can name the account by a name that it got since the login.
#[test]
fn the_join_of_the_bridge_account_sends_no_read() {
    let mut world = World::new(auto_link());
    world.handle(Event::BridgeAccount {
        name: "OldSteve".into(),
        uuid: STEVE,
    });
    let mut actions = world.joins("Steve");
    actions.extend(world.handle(mojang("Steve")));
    assert_eq!(sent(&actions), []);
}

#[test]
fn a_member_whom_only_the_list_shows_sends_no_read() {
    let mut world = World::new((auto_link(), known()));
    let mut actions = world.lists(&["Quill", "Steve", "Alex"]);
    actions.extend(world.passes(DAY));
    assert_eq!(sent(&actions), []);
}

#[test]
fn a_player_whom_mojang_could_not_name_at_the_join_sends_no_read_later() {
    let mut world = World::new(auto_link());
    world.joins("Steve");
    let mut actions = world.handle(no_player("steve"));
    world.passes(HOUR);
    actions.extend(world.lists(&["Quill", "Steve"]));
    actions.extend(world.handle(mojang("Steve")));
    actions.extend(world.passes(HOUR));
    assert_eq!(sent(&actions), []);
}

#[test]
fn turning_the_setting_on_reads_only_the_players_who_join_after_it() {
    let mut world = World::new(Kept {
        player_names: directory_knows(&["Quill", "Alex"]),
        ..Kept::default()
    });
    // Mojang names Steve only after the setting is on.
    let mut actions = world.joins("Steve");
    actions.extend(world.switch());
    actions.extend(world.handle(mojang("Steve")));
    actions.extend(world.lists(&["Quill", "Steve"]));
    actions.extend(world.passes(HOUR));
    assert_eq!(sent(&actions), []);
    let alex = vec![(Fetch::Player(ALEX), APPLICATION)];
    assert_eq!(sent(&world.joins("Alex")), alex);
}
