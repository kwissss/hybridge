// The bridge account is in another guild than the one whose members have the roles and records.
use super::members_page::{BRIDGE_ACCOUNT, four_members, list_of, listed};
use super::player_links::{directory_knows, link};
use super::restarts::Folder;
use super::roles::synced_settings;
use super::*;
use crate::store::Store;

// The core with its database, which each save reaches.
pub(super) struct World {
    folder: Folder,
    pub(super) settings: Settings,
    pub(super) store: Store,
    pub(super) core: Core,
    pub(super) now: Instant,
    // The guild of the last list.
    guild: String,
    // A read of the member list went out and has no answer.
    asked: bool,
}

const NAMES: [&str; 6] = ["Steve", "Alex", "Bob", "Carl", "Dave", "TIDEWATERRRRRRRR"];

pub(super) fn changes<T>(written: Vec<T>) -> RowChanges<T> {
    RowChanges {
        written,
        removed: vec![],
    }
}

fn all_names() -> Vec<PlayerName> {
    let mut names = directory_knows(&NAMES);
    names.last_mut().unwrap().uuid = BRIDGE_ACCOUNT;
    names
}

// What the bridge keeps about Steve, Alex, and Bob as members.
fn member_records() -> Vec<Part> {
    let members = [STEVE, ALEX, BOB];
    vec![
        Part::Links(vec![link(7, "Steve"), link(8, "Alex")]),
        Part::PlayerNames(changes(all_names())),
        Part::LastSeen(changes(
            (members.iter())
                .map(|&uuid| Seen { uuid, at: wall(0) })
                .collect(),
        )),
        Part::JoinDates(
            (members.iter())
                .map(|&uuid| JoinDate {
                    uuid,
                    joined: unix_time(1_690_000_000),
                    celebrated: None,
                })
                .collect(),
        ),
        Part::RankHolds(changes(vec![STEVE])),
        Part::GivenRanks(changes(vec![GivenRank {
            uuid: STEVE,
            rank: "Officer".into(),
        }])),
    ]
}

impl World {
    // The bridge runs in its guild, whose list came.
    pub(super) fn with(settings: Settings, name: &str) -> Self {
        Self::keeping(settings, vec![], name)
    }

    // The same with more in the database than the records of its members.
    pub(super) fn keeping(settings: Settings, more: Vec<Part>, name: &str) -> Self {
        let folder = Folder::new(name);
        let store = Store::open(&folder.0.join("hybridge.db")).unwrap();
        for part in member_records().into_iter().chain(more) {
            store.save(&part, wall(0)).unwrap();
        }
        let mut world = Self::start(folder, store, settings);
        world.list(four_members());
        world
    }

    pub(super) fn new(name: &str) -> Self {
        Self::with(synced_settings().0, name)
    }

    fn start(folder: Folder, store: Store, settings: Settings) -> Self {
        let kept = store.kept(wall(0)).unwrap();
        let (mut core, now) = ready_core_with((settings.clone(), kept));
        core.handle(bot_has_role_sync_permissions(), now);
        Self {
            folder,
            settings,
            store,
            core,
            now,
            guild: String::new(),
            asked: false,
        }
    }

    pub(super) fn restart(self) -> Self {
        let Self {
            folder,
            settings,
            store,
            ..
        } = self;
        drop(store);
        let store = Store::open(&folder.0.join("hybridge.db")).unwrap();
        Self::start(folder, store, settings)
    }

    // As after a lost connection. The same account logs in again.
    pub(super) fn reconnect(&mut self) {
        self.handle(Event::Disconnected(Side::Minecraft));
        self.handle(Event::Connected(Side::Minecraft));
        self.handle(english_header());
    }

    pub(super) fn handle(&mut self, event: Event) -> Vec<Action> {
        if matches!(&event, Event::ChatLine(chat) if chat.text.starts_with("Total Members: ")) {
            self.asked = false;
        }
        let mut actions = self.core.handle(event, self.now);
        for action in &actions {
            match action {
                Action::Save(part) => self.store.save(part, wall(2)).unwrap(),
                Action::SendInGame(text) if text == "g members" => self.asked = true,
                _ => {}
            }
        }
        let answers: Vec<Event> = (actions.iter())
            .filter_map(|action| self.answer(action))
            .collect();
        for answer in answers {
            actions.extend(self.handle(answer));
        }
        actions
    }

    pub(super) fn line(&mut self, text: &str) -> Vec<Action> {
        self.handle(line(text))
    }

    // The ticks of the next seconds.
    pub(super) fn wait(&mut self, seconds: u64) -> Vec<Action> {
        let mut actions = Vec::new();
        for _ in 0..seconds {
            self.now += Duration::from_secs(1);
            actions.extend(self.handle(Event::Tick));
        }
        actions
    }

    // Hypixel answers the read of the member list, once it went out.
    pub(super) fn list(&mut self, events: Vec<Event>) -> Vec<Action> {
        let mut actions = Vec::new();
        for _ in 0..5 {
            if !self.asked {
                actions.extend(self.wait(1));
            }
        }
        for event in events {
            if let Event::ChatLine(chat) = &event
                && let Some(name) = chat.text.strip_prefix("Guild Name: ")
            {
                self.guild = name.into();
            }
            actions.extend(self.handle(event));
        }
        actions.extend(self.wait(8));
        actions
    }

    // The list of the other guild after a restart.
    pub(super) fn list_again(&mut self) -> Vec<Action> {
        self.list(other_guild())
    }

    // The list of the next read, 6 hours later.
    pub(super) fn next_list(&mut self, events: Vec<Event>) -> Vec<Action> {
        self.now += Duration::from_secs(6 * 3600);
        self.asked = false;
        self.list(events)
    }

    // Hypixel's answers to the reads that go out once a list shows the account in a guild.
    // The role worker finishes each job at once.
    fn answer(&self, action: &Action) -> Option<Event> {
        let text = match action {
            Action::SyncRoles(_) | Action::ReadLinkedMembers { .. } => {
                return Some(Event::RoleJobDone);
            }
            Action::SendInGame(text) => text,
            _ => return None,
        };
        match text.as_str() {
            "g mypermissions" => Some(all_permissions_packet()),
            "g info" => {
                let info = super::queries::INFO.join("\n");
                Some(line(&info.replace("Quiet Harbor Lanterns", &self.guild)))
            }
            _ => None,
        }
    }

    // What the store holds about the members of the guild.
    pub(super) fn records(&self) -> Records {
        let kept = self.store.kept(wall(2)).unwrap();
        let mut last_seen: Vec<PlayerUuid> = kept.last_seen.iter().map(|row| row.uuid).collect();
        last_seen.sort();
        let mut join_dates: Vec<PlayerUuid> = kept.join_dates.iter().map(|row| row.uuid).collect();
        join_dates.sort();
        Records {
            last_seen,
            join_dates,
            rank_holds: kept.rank_holds,
            given_ranks: kept.given_ranks.iter().map(|row| row.uuid).collect(),
            departures: kept.departures.len(),
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct Records {
    last_seen: Vec<PlayerUuid>,
    join_dates: Vec<PlayerUuid>,
    rank_holds: Vec<PlayerUuid>,
    given_ranks: Vec<PlayerUuid>,
    departures: usize,
}

// The records of Steve, Alex, and Bob, as `member_records` wrote them.
pub(super) fn all_records() -> Records {
    let mut members = vec![STEVE, ALEX, BOB];
    members.sort();
    Records {
        last_seen: members.clone(),
        join_dates: members,
        rank_holds: vec![STEVE],
        given_ranks: vec![STEVE],
        departures: 0,
    }
}

// The save of the bridge's guild with these members, in the order of their UUIDs.
pub(super) fn guild_saved(members: &[(PlayerUuid, Option<&str>)]) -> Action {
    Action::Save(Part::KeptGuild(Some(KeptGuild {
        name: "Quiet Harbor Lanterns".into(),
        members: (members.iter())
            .map(|(uuid, rank)| (*uuid, rank.map(Rank::from)))
            .collect(),
        question: None,
    })))
}

// The list of a guild with this name, whose Guild Master is the bridge account and whose officer is
// the first of the other members.
pub(super) fn list_of_guild(name: &str, members: &[&str]) -> Vec<Event> {
    list_with(name, "TIDEWATERRRRRRRR", members)
}

pub(super) fn list_with(name: &str, account: &str, members: &[&str]) -> Vec<Event> {
    let row = |member: &str| listed(&format!("[VIP] {member} ●  "), &[member == account]);
    let mut rows = Vec::new();
    for (rank, members) in [
        ("Guild Master", &[account][..]),
        ("Officer", &members[..1]),
        ("Member", &members[1..]),
    ] {
        rows.push(line(&format!("                             -- {rank} --")));
        rows.extend(members.iter().map(|member| row(member)));
        rows.push(line(""));
    }
    let mut events = list_of(rows);
    events[1] = line(&format!("Guild Name: {name}"));
    events
}

pub(super) fn other_guild() -> Vec<Event> {
    list_of_guild("MyGuild", &["Carl", "Dave"])
}

// The list without the line of its last member, so it doesn't add up.
pub(super) fn cut(mut events: Vec<Event>) -> Vec<Event> {
    let is_member =
        |event: &Event| matches!(event, Event::ChatLine(chat) if chat.text.contains('●'));
    let last = events.iter().rposition(is_member).unwrap();
    events.remove(last);
    events
}

pub(super) fn without_name(mut events: Vec<Event>) -> Vec<Event> {
    let is_name = |event: &Event| matches!(event, Event::ChatLine(chat) if chat.text.starts_with("Guild Name: "));
    events.retain(|event| !is_name(event));
    events
}

pub(super) fn role_syncs(actions: &[Action]) -> Vec<&MemberSync> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::SyncRoles(sync) => Some(sync),
            _ => None,
        })
        .collect()
}

// The account was kicked and took the invitation of another guild, whose list came.
pub(super) fn moved(world: &mut World) -> Vec<Action> {
    world.line(super::account_leaves::KICKED);
    let mut actions = world.line(ACCOUNT_JOINED);
    actions.extend(world.list(other_guild()));
    actions
}

#[test]
fn an_account_that_joins_another_guild_takes_no_role_and_no_record() {
    let mut world = World::new("other-guild-join");
    assert_eq!(world.records(), all_records());
    let actions = moved(&mut world);
    assert_eq!(role_syncs(&actions), Vec::<&MemberSync>::new());
    assert_eq!(world.records(), all_records());
}

pub(super) const CONFIRM: &str = "guild-confirm:MyGuild";

fn question() -> Action {
    Action::Alert {
        tag: None,
        failed_try: None,
        channel: Some(LOG_CHANNEL),
        kind: AlertKind::OtherGuild,
        role: None,
        card: Card {
            buttons: vec![Button {
                id: CONFIRM.into(),
                label: "Confirm guild",
                kind: ButtonKind::Red,
                emoji: None,
                disabled: false,
            }],
            ..log_card(
                "⚠️",
                "Bridge account in another guild",
                RED,
                None,
                &[
                    ("Before", "Quiet Harbor Lanterns"),
                    ("After", "MyGuild"),
                    (
                        "Effect",
                        "The members of Quiet Harbor Lanterns keep their roles and records, and Hybridge changes nothing in the guild until an admin confirms it. Then everyone who isn't in MyGuild loses their guild roles and records.",
                    ),
                    (
                        "What to do",
                        "If MyGuild is your guild now, press Confirm guild.",
                    ),
                ],
                15,
            )
        },
    }
}

fn questions(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| {
            matches!(
                action,
                Action::Alert {
                    kind: AlertKind::OtherGuild,
                    ..
                }
            )
        })
        .collect()
}

// The guilds that the questions name.
pub(super) fn asked_about(actions: &[Action]) -> Vec<&str> {
    (questions(actions).iter())
        .filter_map(|action| match action {
            Action::Alert { card, .. } => card.buttons[0].id.strip_prefix("guild-confirm:"),
            _ => None,
        })
        .collect()
}

pub(super) fn press(button: &str, role: u64) -> Event {
    Event::Press(Press {
        roles: vec![NonZeroU64::new(role).unwrap()],
        ..control_press(interaction("b1"), button)
    })
}

fn answered(actions: &[Action]) -> Vec<&Response> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Respond { response, .. } => Some(response),
            _ => None,
        })
        .collect()
}

fn private(text: &str, color: u32) -> Response {
    Response::PrivateCard(answer("Confirm guild", text, color))
}

pub(super) fn no_records() -> Records {
    Records {
        last_seen: vec![],
        join_dates: vec![],
        rank_holds: vec![],
        given_ranks: vec![],
        departures: 0,
    }
}

pub(super) fn sent(actions: &[Action]) -> Vec<&str> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::SendInGame(line) => Some(line.as_str()),
            _ => None,
        })
        .collect()
}

pub(super) fn confirmed(world: &mut World) -> Vec<Action> {
    let mut actions = world.handle(press(CONFIRM, ADMIN_ROLE));
    actions.extend(world.list(other_guild()));
    actions
}

// The bridge account is the only member of both lists.
fn new_members_lost_the_roles(actions: &[Action]) {
    let removed: Vec<u64> = (role_syncs(actions).iter())
        .filter(|sync| {
            sync.remove
                .contains(&super::roles::role(super::roles::MEMBER))
        })
        .map(|sync| sync.member.get())
        .collect();
    assert_eq!(removed, [7, 8]);
}

// The entry about a press of Confirm guild, with the reason when nothing was confirmed.
fn guild_entry(reason: Option<&str>, at: u64) -> Action {
    let mut facts = vec![("Guild", "MyGuild"), ("By", "<@7>")];
    facts.extend(reason.map(|reason| ("Reason", reason)));
    match reason {
        Some(_) => log_entry("❌", "Guild not confirmed", RED, None, &facts, at),
        None => log_entry("🌉", "Guild confirmed", GREEN, None, &facts, at),
    }
}

#[test]
fn an_admin_confirms_the_new_guild_and_its_next_list_counts() {
    let mut world = World::new("other-guild-confirm");
    let actions = moved(&mut world);
    assert_eq!(questions(&actions), [&question()]);
    let refused = world.handle(press(CONFIRM, OFFICER_ROLE));
    assert_eq!(
        answered(&refused),
        [&private("Only admins can confirm the guild.", RED)]
    );
    let reason = Some("Only admins can confirm the guild.");
    assert!(refused.contains(&guild_entry(reason, 23)), "{refused:?}");
    let listed = world.list(other_guild());
    assert_eq!(questions(&listed), Vec::<&Action>::new());
    let mut pressed = world.handle(press(CONFIRM, ADMIN_ROLE));
    assert_eq!(
        answered(&pressed),
        [&private(
            "**MyGuild** is the guild now. Hybridge reads its member list.",
            GREEN
        )]
    );
    assert!(pressed.contains(&guild_entry(None, 36)), "{pressed:?}");
    assert_eq!(world.records(), all_records());
    pressed.extend(world.list(other_guild()));
    assert!(pressed.contains(&Action::SendInGame("g members".into())));
    new_members_lost_the_roles(&pressed);
    assert_eq!(world.records(), no_records());
    let late = world.handle(press(CONFIRM, ADMIN_ROLE));
    assert_eq!(
        answered(&late),
        [&private("This question is out of date.", RED)]
    );
    let reason = Some("This question is out of date.");
    assert!(late.contains(&guild_entry(reason, 44)), "{late:?}");
}
