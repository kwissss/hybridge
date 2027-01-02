// A guild, Hypixel, Discord, and ninjune.dev as a running competition meets them over days: each
// request of the bridge gets its answer, and each save goes into a database.
use std::collections::{HashMap, VecDeque};

use super::board_heads::plain_places;
use super::coleweight::{coleweight, hidden};
use super::coleweight_rounds::{COSTS, costs, leaderboards_on, weighs};
use super::interaction_answers::slash_with;
use super::members_page::{list_of, listed};
use super::panel::{member_press, panel_press};
use super::player_links::{id, link, uuid_for};
use super::restarts::Folder;
use super::*;
use crate::store::Store;

const DAY: u64 = 86_400;
// 2023-11-14 00:00 UTC. A world starts 22 hours, 13 minutes, and 20 seconds later.
const NOVEMBER_14: u64 = 1_699_920_000;

// A time in November 2023, in UTC.
pub(super) fn november(day: u64, hour: u64, minute: u64) -> SystemTime {
    unix_time(NOVEMBER_14 + (day - 14) * DAY + hour * 3_600 + minute * 60)
}

// What ninjune.dev shows for a member.
#[derive(Clone, Copy)]
pub(super) enum Shows {
    Weight(f64),
    Hidden,
    Nothing,
}

pub(super) struct World {
    pub core: Core,
    pub settings: Settings,
    pub shows: HashMap<PlayerUuid, Shows>,
    pub costs: &'static str,
    // The members whom the member list shows, apart from the bridge account.
    pub members: Vec<&'static str>,
    // Whether Mojang answers. The requests without an answer go to the other actions.
    pub mojang_works: bool,
    // Whether Discord takes the posts of cards.
    pub posts_work: bool,
    // Whether the bridge can read Discord's answer to a post, which names the message.
    pub posts_named: bool,
    // Discord's answers to the posts wait for name_posts.
    pub posts_held: bool,
    held: Vec<Event>,
    // Whether the game shows a line of the bridge back.
    pub chat_works: bool,
    // What the bridge did since the test last looked.
    pub posts: Vec<Card>,
    pub edits: Vec<(u64, Card, bool)>,
    pub lines: Vec<String>,
    pub read: Vec<PlayerUuid>,
    // The actions of the ticks that get no answer.
    pub others: Vec<Action>,
    messages: u64,
    folder: Folder,
    store: Store,
    // The instant of the start of the core, and its time.
    start: (Instant, SystemTime),
    now: SystemTime,
    // The world ticks each second for as long as something happens.
    quiet: u32,
}

impl World {
    // The leaderboards are on, the four members of the guild show 100 Coleweight, and the first
    // daily round of the guild is over.
    pub fn new(name: &str) -> World {
        World::with(name, leaderboards_on())
    }

    pub fn with(name: &str, settings: Settings) -> World {
        let folder = Folder::new(name);
        let database = folder.0.join("hybridge.db");
        let members = ["Steve", "Alex", "Bob", "Carl"];
        let store = Store::open(&database).unwrap();
        let links = [(7, "Alex"), (8, "Steve")].map(|(member, player)| link(member, player));
        store.save(&Part::Links(links.to_vec()), wall(0)).unwrap();
        let now = wall(0);
        let mut world = World {
            core: core_from(settings.clone()),
            settings,
            shows: members
                .map(|name| (uuid_for(name), Shows::Weight(100.0)))
                .into(),
            costs: COSTS,
            members: members.to_vec(),
            mojang_works: true,
            posts_work: true,
            posts_named: true,
            posts_held: false,
            held: vec![],
            chat_works: true,
            posts: vec![],
            edits: vec![],
            lines: vec![],
            read: vec![],
            others: vec![],
            messages: 100,
            folder,
            store,
            start: (Instant::now(), now),
            now,
            quiet: 0,
        };
        world.start_again();
        world.go_to(november(14, 22, 30));
        world.forget();
        world
    }

    pub fn forget(&mut self) {
        self.posts.clear();
        self.edits.clear();
        self.lines.clear();
        self.read.clear();
        self.others.clear();
    }

    pub fn weigh(&mut self, rows: &[(PlayerUuid, f64)]) {
        for (uuid, weight) in rows {
            self.shows.insert(*uuid, Shows::Weight(*weight));
        }
    }

    // The bridge stops now and starts at this time with what the database holds.
    pub fn down_until(&mut self, time: SystemTime) {
        self.now = time;
        self.start_again();
    }

    pub fn start_again(&mut self) {
        let database = self.folder.0.join("hybridge.db");
        self.store = Store::open(&database).unwrap();
        let kept = self.store.kept(self.now).unwrap();
        let settings = self.settings.clone().with_wall_start(self.now);
        self.core = core_from((settings, kept));
        self.start = (Instant::now(), self.now);
        self.handle(Event::Connected(Side::Minecraft));
        self.handle(english_header());
        self.handle(Event::Connected(Side::Discord));
        self.handle(account_login("TIDEWATERRRRRRRR"));
    }

    pub fn now(&self) -> SystemTime {
        self.now
    }

    pub fn at(&self) -> Instant {
        let (start, time) = self.start;
        start + self.now.duration_since(time).unwrap()
    }

    // Ticks up to this time, and at it. Each midnight gets a tick of its own.
    pub fn go_to(&mut self, time: SystemTime) {
        loop {
            let others = self.handle(Event::Tick);
            self.others.extend(others);
            if self.now >= time {
                return;
            }
            let second = unix(self.now);
            let step = if self.quiet < 10 {
                1
            } else {
                300 - second % 300
            };
            self.quiet += 1;
            self.now = (self.now + Duration::from_secs(step)).min(time);
        }
    }

    // Mojang's answers to the requests that had none.
    pub fn mojang_answers(&mut self) {
        self.mojang_works = true;
        let mut events = VecDeque::new();
        for action in std::mem::take(&mut self.others) {
            self.answer(action, &mut events);
        }
        for event in events {
            self.handle(event);
        }
    }

    pub fn name_posts(&mut self) {
        self.posts_held = false;
        for posted in std::mem::take(&mut self.held) {
            self.handle(posted);
        }
    }

    // The ID of the newest post of a card.
    pub fn last_message(&self) -> u64 {
        self.messages
    }

    pub fn wait(&mut self, seconds: u64) {
        self.go_to(self.now + Duration::from_secs(seconds));
    }

    // The event, and the answers to the bridge's requests after it. The actions are those
    // without an answer, such as an audit entry.
    pub fn handle(&mut self, event: Event) -> Vec<Action> {
        let before = self.others.len();
        let mut events = VecDeque::from([event]);
        while let Some(event) = events.pop_front() {
            for action in self.core.handle(event, self.at()) {
                self.answer(action, &mut events);
            }
        }
        self.others.split_off(before)
    }

    fn answer(&mut self, action: Action, events: &mut VecDeque<Event>) {
        match action {
            Action::Save(part) => self.store.save(&part, self.now).unwrap(),
            Action::Fetch(Fetch::ColeweightCosts) => events.push_back(costs(self.costs)),
            Action::Fetch(Fetch::Coleweight(uuid)) => {
                self.quiet = 0;
                self.read.push(uuid);
                events.push_back(match self.shows.get(&uuid) {
                    Some(Shows::Weight(weight)) => weighs(uuid, *weight, "Apple"),
                    Some(Shows::Hidden) => fetched(coleweight(uuid), &hidden()),
                    _ => super::lookups::answered(coleweight(uuid), 502, "{}"),
                });
            }
            Action::Fetch(Fetch::UuidOfName(name)) if self.mojang_works => {
                let known = ["Steve", "Alex", "Bob", "Carl", "Dave", "TIDEWATERRRRRRRR"];
                let name = known.into_iter().find(|n| n.eq_ignore_ascii_case(&name));
                events.push_back(super::player_links::mojang(name.unwrap()));
            }
            Action::Fetch(Fetch::UuidsOfNames(names)) if self.mojang_works => {
                let players: Vec<String> = (names.iter())
                    .map(|name| {
                        let mut player = name.clone();
                        player[..1].make_ascii_uppercase();
                        let uuid = match player.as_str() {
                            "Tidewaterrrrrrrr" => super::members_page::BRIDGE_ACCOUNT,
                            player => uuid_for(player),
                        };
                        format!(r#"{{"id":"{uuid}","name":"{player}"}}"#)
                    })
                    .collect();
                let body = format!("[{}]", players.join(","));
                events.push_back(fetched(Fetch::UuidsOfNames(names), &body));
            }
            Action::Post {
                tag,
                post: Post::Card { card, .. },
            } if !self.posts_named => {
                self.posts.push(card);
                events.push_back(Event::PostedWithoutId(tag));
            }
            Action::Post {
                tag,
                post: Post::Card { channel, card },
            } => {
                self.messages += 1;
                let message = self.posts_work.then_some(MessageRef {
                    channel,
                    message: id(self.messages),
                });
                self.posts.push(card);
                let posted = Event::Posted { tag, message };
                if self.posts_held {
                    self.held.push(posted);
                } else {
                    events.push_back(posted);
                }
            }
            Action::EditMessage {
                message,
                card,
                enabled,
                ..
            } => self.edits.push((message.message.get(), card, enabled)),
            Action::SendInGame(line) => {
                self.quiet = 0;
                self.game_answers(&line, events);
            }
            action => self.others.push(action),
        }
    }

    fn game_answers(&mut self, sent: &str, events: &mut VecDeque<Event>) {
        if let Some(text) = sent.strip_prefix("gc ") {
            if !text.starts_with("Bridge is") {
                self.lines.push(text.into());
            }
            if self.chat_works {
                events.push_back(echo(text));
            }
        } else if sent == "g members" {
            let names: String = (self.members.iter())
                .map(|name| format!("{name} ●  "))
                .collect();
            events.extend(list_of(vec![
                line("                             -- Guild Master --"),
                listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
                line("                             -- Member --"),
                listed(&names, &vec![false; self.members.len()]),
            ]));
        } else if sent == "g permissions" {
            events.extend(GUILD_MASTER.map(line));
        } else if sent == "g info" {
            events.extend(queries::INFO.map(line));
        }
    }

    // The member's press on a card, and the text of the private answer.
    pub fn presses(&mut self, button: &str, member: u64) -> String {
        let actions = self.handle(super::player_links::press(button, member));
        answered(&actions)
    }

    // The slash command of the member with ID 7, who is Alex, and the text of the answer.
    pub fn on_discord(&mut self, choice: &str) -> String {
        self.wait(10);
        let actions = self.handle(slash_with(OTHER_CHANNEL, "competition", &[choice]));
        answered(&actions)
    }

    // The line that a command of the player brings into the game.
    pub fn in_game(&mut self, player: &str, command: &str) -> String {
        self.wait(10);
        self.lines.clear();
        self.handle(line(&format!("Guild > [VIP] {player} [Member]: {command}")));
        self.wait(5);
        self.lines.pop().expect("an answer")
    }

    // An admin's press on a page of /config, which opens first, and the panel after it.
    pub fn on_page(&mut self, page: &str, control: &str, values: &[&str]) -> Vec<Action> {
        self.open(page);
        self.handle(panel_press(control, values, "b1"))
    }

    pub fn open(&mut self, page: &str) -> Vec<Action> {
        let open = format!("open:{page}");
        self.handle(member_press(&open, &[], &[ADMIN_ROLE], false, "t1"))
    }

    // Plans a competition on its page. The refusal, if it is refused.
    pub fn plan(&mut self, name: &str, first: &str, last: &str) -> Option<String> {
        let actions = self.on_page(
            "competitions",
            "competitions:save",
            &[name, first, last, ""],
        );
        refusal(&actions)
    }

    // A list with a name that no player has at Mojang, in place of Steve's.
    pub fn shows_steve_by_an_old_name(&mut self) {
        self.members = vec!["Alex", "Bob", "Carl", "Oldsteve"];
        self.mojang_works = false;
        self.start_again();
        self.wait(5);
        self.handle(no_player("oldsteve"));
        self.wait(5);
    }

    // What the database holds.
    pub fn kept(&self) -> Kept {
        self.store.kept(self.now).unwrap()
    }

    pub fn stored(&self) -> Vec<Competition> {
        self.kept().competitions
    }
}

pub(super) fn refusal(actions: &[Action]) -> Option<String> {
    actions.iter().find_map(|action| match action {
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        } => Some(card.sections.join("\n")),
        _ => None,
    })
}

fn answered(actions: &[Action]) -> String {
    let answer = actions.iter().find_map(|action| match action {
        Action::Respond {
            response: Response::PrivateCard(card) | Response::Card(card),
            ..
        } => Some(plain_places(&card.sections.join("\n"))),
        _ => None,
    });
    answer.unwrap_or_else(|| panic!("{actions:?}"))
}
