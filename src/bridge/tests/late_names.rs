// The bridge can see a player before Mojang answers with their UUID. Any sequence of logins, chat
// lines, leaves, and member lists then ends in the same state as when the bridge knew the names
// from the start.
use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::live_answers::told;
use super::members_page::{list_of, listed};
use super::panel::member_press;
use super::player_links::directory_knows;
use super::*;

const PLAYERS: [(&str, PlayerUuid); 2] = [("Steve", STEVE), ("Alex", ALEX)];

// It names a Discord account and no time of a login.
const PROFILE: &str = r#"{"success":true,"player":{"displayname":"hidden","socialMedia":{"links":{"DISCORD":"steve"}}}}"#;

#[derive(Debug, Clone, Copy)]
enum Step {
    // A login or a logout.
    Login(usize),
    Chat(usize),
    // A join or a leave.
    Guild(usize),
    // By the other player.
    Kick(usize),
    // An officer opens the members page, which can read the member list again.
    MembersPage,
    // Mojang answers the lookup of the name.
    Named(usize),
}

// The seconds before the step, and the step.
fn step() -> impl Strategy<Value = (u64, Step)> {
    let player = 0..PLAYERS.len();
    let step = prop_oneof![
        4 => player.clone().prop_map(Step::Login),
        4 => player.clone().prop_map(Step::Chat),
        2 => player.clone().prop_map(Step::Guild),
        1 => player.clone().prop_map(Step::Kick),
        1 => Just(Step::MembersPage),
        2 => player.prop_map(Step::Named),
    ];
    (prop::sample::select(vec![1, 5, 15, 70]), step)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Outside,
    Offline,
    Online,
}

struct Guild([Place; 2]);

impl Guild {
    // What Hypixel shows for the step, or nothing if it cannot happen now.
    fn lines(&mut self, step: Step) -> Vec<Event> {
        let (text, player, place) = match step {
            Step::Login(player) => match self.0[player] {
                Place::Outside => return vec![],
                Place::Offline => ("Guild > {} joined.", player, Place::Online),
                Place::Online => ("Guild > {} left.", player, Place::Offline),
            },
            Step::Chat(player) if self.0[player] == Place::Online => {
                ("Guild > [VIP] {} [Member]: hi", player, Place::Online)
            }
            Step::Guild(player) => match self.0[player] {
                Place::Outside => ("[VIP] {} joined the guild!", player, Place::Online),
                _ => ("[VIP] {} left the guild!", player, Place::Outside),
            },
            Step::Kick(player)
                if self.0[player] != Place::Outside && self.0[1 - player] == Place::Online =>
            {
                let kick = "[VIP] {} was kicked from the guild by [VIP] <>!";
                (kick, player, Place::Outside)
            }
            _ => return vec![],
        };
        self.0[player] = place;
        let text = text
            .replace("{}", PLAYERS[player].0)
            .replace("<>", PLAYERS[1 - player].0);
        vec![line(&text)]
    }

    fn member_list(&self) -> Vec<Event> {
        let mut rows = vec![
            line("                             -- Guild Master --"),
            listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        ];
        let (names, online): (Vec<String>, Vec<bool>) = (PLAYERS.iter().zip(self.0))
            .filter(|(_, place)| *place != Place::Outside)
            .map(|((name, _), place)| (format!("[VIP] {name} ●  "), place == Place::Online))
            .unzip();
        if !online.is_empty() {
            rows.push(line("                             -- Member --"));
            rows.push(listed(&names.concat(), &online));
        }
        list_of(rows)
    }
}

// The saved rows, as the database holds them.
#[derive(Debug, Default, PartialEq)]
struct Rows {
    last_seen: BTreeMap<PlayerUuid, SystemTime>,
    // Without their times, because a late name delays them.
    first_listed: BTreeSet<PlayerUuid>,
    departures: Vec<Departure>,
    joined: BTreeMap<PlayerUuid, SystemTime>,
    join_links: Vec<JoinLink>,
}

struct World {
    core: Core,
    guild: Guild,
    now: Instant,
    rows: Rows,
    // The names that Mojang has not answered yet, in lowercase.
    asked: BTreeSet<String>,
}

impl World {
    fn new(guild: Guild, player_names: Vec<PlayerName>) -> Self {
        let kept = Kept {
            player_names,
            ..Kept::default()
        };
        let (core, now) = ready_core_with((settings().with_auto_link(true), kept));
        let mut world = Self {
            core,
            guild,
            now,
            rows: Rows::default(),
            asked: BTreeSet::new(),
        };
        // The login asked for it.
        world.list_members();
        all_permissions(&mut world.core, now);
        world.now = guild_info_answered(&mut world.core, now);
        world
    }

    fn list_members(&mut self) {
        for event in self.guild.member_list() {
            self.handle(event);
        }
    }

    fn handle(&mut self, event: Event) -> Vec<Action> {
        let mut actions = self.core.handle(event, self.now);
        let mut answers = Vec::new();
        for action in &actions {
            match action {
                Action::Fetch(fetch @ Fetch::OnlineStatus(_)) => {
                    let offline = r#"{"success":true,"session":{"online":false}}"#;
                    answers.push(fetched(fetch.clone(), offline));
                }
                Action::Fetch(fetch @ Fetch::Player(_)) => {
                    answers.push(fetched(fetch.clone(), PROFILE));
                }
                Action::Save(Part::JoinLinks(rows)) => {
                    self.rows.join_links = rows.clone();
                    self.rows.join_links.sort_by_key(|row| row.uuid);
                }
                Action::Fetch(Fetch::UuidOfName(name)) => {
                    self.asked.insert(name.clone());
                }
                Action::Fetch(Fetch::UuidsOfNames(names)) => {
                    self.asked.extend(names.iter().cloned());
                }
                Action::Save(Part::LastSeen(changes)) => {
                    let written = changes.written.iter().map(|row| (row.uuid, row.at));
                    self.rows.last_seen.extend(written);
                    for uuid in &changes.removed {
                        self.rows.last_seen.remove(uuid);
                    }
                }
                Action::Save(Part::FirstListed(changes)) => {
                    let written = changes.written.iter().map(|row| row.uuid);
                    self.rows.first_listed.extend(written);
                    for uuid in &changes.removed {
                        self.rows.first_listed.remove(uuid);
                    }
                }
                Action::Save(Part::Departures(rows)) => {
                    self.rows.departures = rows.clone();
                    // A page shows the departures of one player in their order, so only the order
                    // of two players does not matter.
                    self.rows.departures.sort_by_key(|row| row.uuid);
                }
                Action::Save(Part::JoinDates(rows)) => {
                    self.rows.joined = rows.iter().map(|row| (row.uuid, row.joined)).collect();
                }
                Action::SendInGame(line) if line == "g members" => self.list_members(),
                _ => {}
            }
        }
        for answer in answers {
            actions.extend(self.handle(answer));
        }
        actions
    }

    fn pass(&mut self, seconds: u64) {
        self.now += Duration::from_secs(seconds);
        self.handle(Event::Tick);
    }

    fn named(&mut self, (name, uuid): (&str, PlayerUuid)) -> Vec<Action> {
        let asked = name.to_lowercase();
        if !self.asked.remove(&asked) {
            return vec![];
        }
        let body = format!(r#"{{"id":"{}","name":"{name}"}}"#, uuid.as_str());
        self.handle(fetched(Fetch::UuidOfName(asked), &body))
    }

    fn seen(&mut self, (name, uuid): (&str, PlayerUuid)) -> String {
        let mut actions = self.handle(discord("Alice", &format!("!seen {name}")));
        actions.extend(self.named((name, uuid)));
        told(shown_over_time(&mut self.core, actions, self.now)).1
    }

    fn members(&mut self) -> String {
        let actions = self.handle(slash("list", 9, "t0"));
        let card = actions.iter().find_map(|action| match action {
            Action::Respond {
                response: Response::Card(card),
                ..
            } => Some(card.sections.join("\n")),
            _ => None,
        });
        card.unwrap_or_else(|| panic!("{actions:?}"))
    }
}

// What the members see at the end, and what the database holds.
fn end(online: [bool; 2], steps: &[(u64, Step)], known: Vec<PlayerName>) -> (Vec<String>, Rows) {
    let guild = Guild(online.map(|online| match online {
        true => Place::Online,
        false => Place::Offline,
    }));
    let mut world = World::new(guild, known);
    for &(seconds, step) in steps {
        world.pass(seconds);
        match step {
            Step::Named(player) => {
                world.named(PLAYERS[player]);
            }
            Step::MembersPage => {
                let press = member_press("open:members", &[], &[OFFICER_ROLE], false, "t1");
                world.handle(press);
            }
            _ => {}
        }
        for event in world.guild.lines(step) {
            world.handle(event);
        }
    }
    for _ in 0..3 {
        world.pass(10);
        for player in PLAYERS {
            world.named(player);
        }
    }
    let mut shown = vec![world.members()];
    for player in PLAYERS {
        shown.push(world.seen(player));
        world.pass(20);
    }
    // Each member list moves the time of the members online, and a late name can delay a list.
    for ((_, uuid), place) in PLAYERS.iter().zip(world.guild.0) {
        if let Some(at) = world.rows.last_seen.get_mut(uuid)
            && place == Place::Online
        {
            *at = std::time::UNIX_EPOCH;
        }
    }
    (shown, world.rows)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        ..ProptestConfig::with_failure_persistence(FileFailurePersistence::WithSource(
            "proptest-regressions",
        ))
    })]

    #[test]
    fn a_name_that_mojang_answers_late_changes_nothing(
        online in any::<[bool; 2]>(),
        steps in prop::collection::vec(step(), 1..20),
    ) {
        let known = end(online, &steps, directory_knows(&["Steve", "Alex"]));
        prop_assert_eq!(end(online, &steps, Vec::new()), known);
    }
}
