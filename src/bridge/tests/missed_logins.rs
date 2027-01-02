// The logins that came without a notification. Three of them show that the guild join and leave
// notifications of the bridge account are off.
use super::account_leaves::KICKED;
use super::game_lines::ACCOUNT_JOINED;
use super::members_page::{list_of, listed};
use super::player_links::{directory_knows, mojang};
use super::*;

pub(super) const SWITCH: &str = "g notifications";
const DASHES: &str = "-----------------------------------------------------";
const ACCOUNT: &str = "TIDEWATERRRRRRRR";
const DAY: u64 = 24 * 3600;

// captured 2027-01-01: the answers to /g notifications.
pub(super) const ENABLED: &str = "Enabled guild join/leave notifications!";
pub(super) const DISABLED: &str = "Disabled guild join/leave notifications!";
pub(super) const WAIT: &str = "Please wait before doing that again!";

// What happens to a sent /g notifications.
#[derive(Clone, Copy)]
pub(super) enum Answer {
    Framed(&'static str),
    OnePacket(&'static str),
    Plain(&'static str),
    None,
    Disconnect,
}

// A bridge whose guild answers its reads. Hypixel knows who of the members is online.
pub(super) struct World {
    core: Core,
    now: Instant,
    guild: &'static str,
    members: Vec<&'static str>,
    online: Vec<&'static str>,
    connected: bool,
    // The answers to the next /g notifications, and the one to all after them.
    pub(super) answers: Vec<Answer>,
    pub(super) then: Answer,
    // When each /g notifications went out.
    switched: Vec<Instant>,
    gave_up: usize,
    pub(super) guild_reads: usize,
    // Whether the game shows the lines of the bridge account back.
    pub(super) shows_lines: bool,
}

impl World {
    // The player directory knows the members of the first list, and all of them are offline.
    pub(super) fn new() -> Self {
        Self::knowing(&["Steve", "Alex", "Bob", "Carl", "Dave"])
    }

    fn knowing(names: &[&str]) -> Self {
        Self::with(settings(), names)
    }

    fn with(settings: Settings, names: &[&str]) -> Self {
        let kept = Kept {
            player_names: directory_knows(names),
            ..Kept::default()
        };
        let mut world = World {
            core: core_from((settings, kept)),
            now: Instant::now(),
            guild: "Quiet Harbor Lanterns",
            members: vec!["Steve", "Alex", "Bob", "Carl", "Dave"],
            online: vec![],
            connected: false,
            answers: vec![],
            then: Answer::Framed(ENABLED),
            switched: vec![],
            gave_up: 0,
            guild_reads: 0,
            shows_lines: true,
        };
        world.handle(Event::Connected(Side::Discord));
        world.login(ACCOUNT);
        world.wait(20);
        world
    }

    fn login(&mut self, account: &str) {
        self.handle(account_login(account));
        self.connected = true;
        for event in with_header(Event::Connected(Side::Minecraft)) {
            self.handle(event);
        }
    }

    pub(super) fn disconnect(&mut self) {
        self.connected = false;
        self.handle(Event::Disconnected(Side::Minecraft));
    }

    pub(super) fn reconnect(&mut self) {
        self.login(ACCOUNT);
        self.wait(20);
    }

    pub(super) fn handle(&mut self, event: Event) {
        for action in self.core.handle(event, self.now) {
            match action {
                Action::SendInGame(text) => self.answer(&text),
                Action::LogNotificationsOff => self.gave_up += 1,
                _ => {}
            }
        }
    }

    pub(super) fn line(&mut self, text: &str) {
        self.handle(line(text));
    }

    fn lines(&mut self, lines: &[&str]) {
        for text in lines {
            self.line(text);
        }
    }

    fn answer(&mut self, text: &str) {
        match text {
            "g members" => {
                self.guild_reads += 1;
                for event in self.list() {
                    self.handle(event);
                }
            }
            "g mypermissions" => self.handle(all_permissions_packet()),
            "g info" => {
                let info = queries::INFO.join("\n");
                self.line(&info.replace("Quiet Harbor Lanterns", self.guild));
            }
            SWITCH => {
                self.switched.push(self.now);
                let answer = if self.answers.is_empty() {
                    self.then
                } else {
                    self.answers.remove(0)
                };
                match answer {
                    Answer::Framed(text) => self.lines(&[DASHES, text, DASHES]),
                    Answer::OnePacket(text) => self.line(&format!("{DASHES}\n{text}\n{DASHES}")),
                    Answer::Plain(text) => self.line(text),
                    Answer::None => {}
                    Answer::Disconnect => self.disconnect(),
                }
            }
            _ => {
                if self.shows_lines
                    && let Some(text) = text.strip_prefix("gc ")
                {
                    self.handle(echo(text));
                }
            }
        }
    }

    fn list(&self) -> Vec<Event> {
        let mut rows = vec![
            line("                             -- Guild Master --"),
            listed(&format!("[VIP+] {ACCOUNT} ●  "), &[true]),
            line(""),
            line("                             -- Member --"),
        ];
        rows.extend((self.members.iter()).map(|member| {
            listed(
                &format!("[VIP] {member} ●  "),
                &[self.online.contains(member)],
            )
        }));
        let mut events = list_of(rows);
        events[1] = line(&format!("Guild Name: {}", self.guild));
        events
    }

    pub(super) fn wait(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.now += Duration::from_secs(1);
            if self.connected {
                self.handle(Event::Tick);
            }
        }
    }

    // The bridge reads the list again after 6 hours.
    pub(super) fn next_list(&mut self) {
        let reads = self.guild_reads;
        self.now += Duration::from_secs(6 * 3600);
        self.wait(10);
        assert!(self.guild_reads > reads, "the list came");
    }

    pub(super) fn chats(&mut self, member: &str) {
        self.line(&format!("Guild > [VIP] {member} [Member]: hi"));
        self.wait(2);
    }

    // Logins without a notification, which the bridge sees in guild chat.
    pub(super) fn misses(&mut self, members: &[&str]) {
        for member in members {
            self.chats(member);
        }
    }

    // How many /g notifications went out.
    pub(super) fn sent(&self) -> usize {
        self.switched.len()
    }

    // The seconds between them.
    pub(super) fn pauses(&self) -> Vec<u64> {
        (self.switched.windows(2))
            .map(|pair| (pair[1] - pair[0]).as_secs())
            .collect()
    }

    pub(super) fn gave_up(&self) -> usize {
        self.gave_up
    }
}

// Mojang's answer for a member who changed their name.
fn new_name(name: &str, uuid: PlayerUuid) -> Event {
    let body = format!(r#"{{"id":"{uuid}","name":"{name}"}}"#);
    fetched(Fetch::UuidOfName(name.to_ascii_lowercase()), &body)
}

type Step = fn(&mut World);

// Each case ends with how many /g notifications went out.
fn check(cases: &[(&str, Step, usize)]) {
    for (name, steps, sent) in cases {
        let mut world = World::new();
        steps(&mut world);
        world.wait(10);
        assert_eq!(world.sent(), *sent, "{name}");
    }
}

#[test]
fn three_missed_logins_of_different_members_turn_the_notifications_on() {
    check(&[
        ("two", |world| world.misses(&["Steve", "Alex"]), 0),
        ("three", |world| world.misses(&["Steve", "Alex", "Bob"]), 1),
        (
            "three of the same member",
            |world| {
                for _ in 0..3 {
                    world.chats("Steve");
                    world.next_list();
                }
            },
            0,
        ),
        (
            "two in chat and one in the next list",
            |world| {
                world.misses(&["Steve", "Alex"]);
                world.online = vec!["Bob"];
                world.next_list();
            },
            1,
        ),
        (
            "three in the next list",
            |world| {
                world.online = vec!["Steve", "Alex", "Bob"];
                world.next_list();
            },
            1,
        ),
        (
            "three in officer chat",
            |world| {
                for member in ["Steve", "Alex", "Bob"] {
                    world.line(&format!("Officer > [VIP] {member} [Officer]: hi"));
                }
            },
            0,
        ),
    ]);
}

#[test]
fn a_notification_sets_the_count_back() {
    check(&[
        (
            "a login",
            |world| {
                world.misses(&["Steve", "Alex"]);
                world.line("Guild > Carl joined.");
                world.misses(&["Bob", "Dave"]);
            },
            0,
        ),
        (
            "a logout",
            |world| {
                world.misses(&["Steve", "Alex"]);
                world.line("Guild > Steve left.");
                world.misses(&["Bob", "Dave"]);
            },
            0,
        ),
        (
            "one whose player nobody finds",
            |world| {
                world.misses(&["Steve", "Alex"]);
                world.line("Guild > Ghost joined.");
                world.handle(no_player("ghost"));
                world.misses(&["Bob", "Dave"]);
            },
            0,
        ),
        (
            "one whose lookup still runs",
            |world| {
                world.misses(&["Steve", "Alex"]);
                world.line("Guild > Ghost joined.");
                world.misses(&["Bob", "Dave"]);
            },
            0,
        ),
        (
            "three missed after it",
            |world| {
                world.misses(&["Steve", "Alex"]);
                world.line("Guild > Ghost joined.");
                world.misses(&["Bob", "Carl", "Dave"]);
            },
            1,
        ),
        (
            "three missed after the logout notification of one of them",
            |world| {
                world.chats("Steve");
                world.line("Guild > Steve left.");
                world.misses(&["Steve", "Alex", "Bob"]);
            },
            1,
        ),
    ]);
}

#[test]
fn a_notification_sets_the_count_back_while_the_login_posts_are_off() {
    let settings = settings().with_login_notices(LoginNotices::Off);
    let mut world = World::with(settings, &["Steve", "Alex", "Bob", "Carl", "Dave"]);
    world.misses(&["Steve", "Alex"]);
    world.line("Guild > Carl joined.");
    world.misses(&["Bob", "Dave"]);
    assert_eq!(world.sent(), 0);
}

#[test]
fn a_member_whom_the_bridge_did_not_have_as_offline_does_not_count() {
    check(&[
        (
            "three who were offline in the last list",
            |world| {
                world.next_list();
                world.misses(&["Steve", "Alex", "Bob"]);
            },
            1,
        ),
        (
            "three who joined the guild since the last list",
            |world| {
                for member in ["Steve", "Alex", "Bob"] {
                    world.line(&format!("[VIP] {member} joined the guild!"));
                }
                world.misses(&["Steve", "Alex", "Bob"]);
            },
            0,
        ),
        (
            "three who joined the guild and are online in the next list",
            |world| {
                world.members.extend(["Erin", "Finn", "Gwen"]);
                for member in ["Erin", "Finn", "Gwen"] {
                    world.line(&format!("[VIP] {member} joined the guild!"));
                    world.handle(mojang(member));
                }
                world.online = vec!["Erin", "Finn", "Gwen"];
                world.next_list();
            },
            0,
        ),
        (
            "three who joined the guild and logged out since the last list",
            |world| {
                for member in ["Steve", "Alex", "Bob"] {
                    world.line(&format!("[VIP] {member} joined the guild!"));
                    world.line(&format!("Guild > {member} left."));
                }
                world.misses(&["Steve", "Alex", "Bob"]);
            },
            0,
        ),
        (
            "a second list with the same members online",
            |world| {
                world.online = vec!["Steve", "Alex"];
                world.next_list();
                world.next_list();
                world.next_list();
            },
            0,
        ),
        (
            "members who were online in the last list",
            |world| {
                world.online = vec!["Steve", "Alex", "Bob"];
                world.line("Guild > Steve joined.");
                world.line("Guild > Alex joined.");
                world.line("Guild > Bob joined.");
                world.next_list();
                world.misses(&["Steve", "Alex", "Bob"]);
            },
            0,
        ),
    ]);
}

#[test]
fn a_name_of_the_list_without_a_uuid_does_not_count_until_the_next_list() {
    let mut world = World::knowing(&[]);
    for member in ["Steve", "Alex", "Bob"] {
        world.chats(member);
        world.handle(mojang(member));
    }
    assert_eq!(world.sent(), 0, "before the next list");
    world.next_list();
    world.misses(&["Steve", "Alex", "Bob"]);
    assert_eq!(world.sent(), 1, "after it");
}

// Steve has a new name in the second list, and Mojang names him only later.
#[test]
fn a_new_list_counts_a_name_whose_uuid_comes_later() {
    let mut world = World::new();
    world.misses(&["Alex", "Bob"]);
    world.members[0] = "NewSteve";
    world.online = vec!["NewSteve"];
    world.next_list();
    assert_eq!(world.sent(), 0, "no UUID yet");
    world.handle(new_name("NewSteve", STEVE));
    world.wait(5);
    assert_eq!(world.sent(), 1);
}

// Steve wrote or was listed under his new name before the notification, and Mojang names him after it.
#[test]
fn a_login_missed_before_a_notification_does_not_count_after_it() {
    let sights: [(&str, Step); 2] = [
        ("in chat", |world| world.chats("NewSteve")),
        ("in the list", |world| {
            world.members[0] = "NewSteve";
            world.online = vec!["NewSteve"];
            world.next_list();
        }),
    ];
    for (name, sight) in sights {
        let mut world = World::new();
        sight(&mut world);
        world.line("Guild > Dave left.");
        world.handle(new_name("NewSteve", STEVE));
        world.misses(&["Alex", "Bob"]);
        world.wait(5);
        assert_eq!(world.sent(), 0, "{name}");
        world.chats("Carl");
        world.wait(5);
        assert_eq!(world.sent(), 1, "{name}");
    }
}

#[test]
fn the_list_that_ends_a_gap_counts_nobody_and_keeps_the_count() {
    let mut world = World::new();
    world.misses(&["Steve", "Alex"]);
    world.disconnect();
    world.online = vec!["Bob", "Carl", "NewDave"];
    world.members[4] = "NewDave";
    world.wait(60);
    world.reconnect();
    world.handle(new_name("NewDave", DAVE));
    world.chats("Bob");
    world.wait(5);
    assert_eq!(world.sent(), 0, "the list after the gap");
    world.online = vec![];
    world.next_list();
    world.chats("Carl");
    world.wait(5);
    assert_eq!(world.sent(), 1, "a third member after the next list");
}

#[test]
fn a_chat_line_before_the_first_list_after_a_gap_does_not_count() {
    let mut world = World::new();
    world.misses(&["Steve", "Alex"]);
    world.disconnect();
    world.login(ACCOUNT);
    world.chats("Bob");
    world.wait(20);
    assert_eq!(world.sent(), 0);
}

#[test]
fn another_guild_starts_the_count_over() {
    let mut world = World::new();
    world.misses(&["Steve", "Alex"]);
    world.line(KICKED);
    world.guild = "MyGuild";
    world.members = vec!["Bob", "Carl", "Dave"];
    world.line(ACCOUNT_JOINED);
    world.wait(20);
    world.misses(&["Bob", "Carl"]);
    world.wait(5);
    assert_eq!(world.sent(), 0, "two in the new guild");
    world.chats("Dave");
    world.wait(5);
    assert_eq!(world.sent(), 1, "three in the new guild");
}

#[test]
fn a_run_starts_at_most_once_a_day() {
    let mut world = World::new();
    world.misses(&["Steve", "Alex", "Bob"]);
    world.wait(5);
    assert_eq!(world.sent(), 1);
    world.next_list();
    world.misses(&["Steve", "Alex", "Bob"]);
    world.wait(5);
    assert_eq!(world.sent(), 1, "the same day");
    world.now += Duration::from_secs(DAY);
    world.wait(20);
    assert_eq!(world.sent(), 2, "the next day");
}

#[test]
fn another_bridge_account_starts_the_count_and_the_day_over() {
    let mut world = World::new();
    world.misses(&["Steve", "Alex", "Bob"]);
    world.wait(5);
    world.next_list();
    world.misses(&["Steve", "Alex"]);
    world.disconnect();
    world.login("PolarBlunk");
    world.wait(20);
    world.chats("Bob");
    world.wait(5);
    assert_eq!(world.sent(), 1, "the count starts over");
    world.misses(&["Carl", "Dave"]);
    world.wait(5);
    assert_eq!(world.sent(), 2, "on the same day");
}
