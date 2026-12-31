use super::*;

// What a test core starts from: its settings, the state kept from an earlier run, or both, and
// the numbers that it draws.
pub(super) trait Start {
    fn start(self) -> (Settings, Kept, Random);
}

fn zeros() -> Random {
    Box::new(|_| 0)
}

impl Start for Settings {
    fn start(self) -> (Settings, Kept, Random) {
        (self, Kept::default(), zeros())
    }
}

impl Start for Kept {
    fn start(self) -> (Settings, Kept, Random) {
        (settings(), self, zeros())
    }
}

impl Start for (Settings, Kept) {
    fn start(self) -> (Settings, Kept, Random) {
        (self.0, self.1, zeros())
    }
}

impl Start for (Settings, Kept, Random) {
    fn start(self) -> (Settings, Kept, Random) {
        self
    }
}

pub(super) fn core_from(start: impl Start) -> Core {
    let (settings, kept, random) = start.start();
    Core::new(settings, kept, random)
}

// The adapter's report of a login, with the bridge account's UUID.
pub(super) fn account_login(name: &str) -> Event {
    let uuid = match name {
        "TIDEWATERRRRRRRR" => members_page::BRIDGE_ACCOUNT,
        _ => player_links::uuid_for(name),
    };
    Event::BridgeAccount {
        name: name.into(),
        uuid,
    }
}

// Both connections are up, and the bridge account is known.
pub(super) fn ready_core() -> (Core, Instant) {
    ready_core_with(settings())
}

// The player directory knows Steve, so his commands in the game run at once.
pub(super) fn knows_steve() -> Kept {
    Kept {
        player_names: player_links::directory_knows(&["Steve"]),
        ..Kept::default()
    }
}

// Discord member 9, who writes in the bridge channel, is linked to Steve.
pub(super) fn linked_steve() -> Kept {
    Kept {
        links: vec![player_links::link(9, "Steve")],
        player_names: player_links::directory_knows(&["Steve", "Alex", "Refraction", "_Foo_"]),
        ..Kept::default()
    }
}

pub(super) fn ready_core_with(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = connected_core_with(start);
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    (core, now)
}

// Like ready_core_with, once the member list showed the account in a guild, and the read of its
// permissions and the guild info came, so no guild command waits for an answer. The core is
// settled 3 seconds after the wall clock of the settings.
pub(super) fn settled_core_with(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = ready_core_with(wall_clock_earlier(start));
    feed_online_list(&mut core, now);
    all_permissions(&mut core, now);
    let settled = guild_info_answered(&mut core, now);
    (core, settled)
}

// The read of the permissions went out with the member list, and the guild info goes out a
// second later. The time returned is when the next line can go out.
pub(super) fn guild_info_sent(core: &mut Core, now: Instant) -> Instant {
    core.handle(Event::Tick, now + Duration::from_secs(1));
    now + Duration::from_secs(2)
}

// The guild info goes out a second after the read of the permissions, and Hypixel answers it.
// The time returned is when the next line can go out.
pub(super) fn guild_info_answered(core: &mut Core, now: Instant) -> Instant {
    let later = guild_info_sent(core, now);
    for text in queries::INFO {
        core.handle(line(text), now + Duration::from_secs(1));
    }
    later
}

// The guild info takes a second of its own after the read of the permissions.
fn wall_clock_earlier(start: impl Start) -> (Settings, Kept, Random) {
    let (settings, kept, random) = start.start();
    let wall_start = settings.wall_start() - Duration::from_secs(1);
    (settings.with_wall_start(wall_start), kept, random)
}

// The member list, which the bridge reads every 6 hours, comes before a test looks at the time
// after it.
pub(super) fn member_list_came(core: &mut Core, now: Instant) {
    let sent = core.handle(Event::Tick, now);
    assert_eq!(sends(sent), [Action::SendInGame("g members".into())]);
    feed_online_list(core, now);
}

pub(super) fn settled_core() -> (Core, Instant) {
    settled_core_with(settings())
}

pub(super) fn connected_core() -> (Core, Instant) {
    connected_core_with(settings())
}

// The bridge account went to Limbo, sent its online line, and asked for the member list, and the
// next send goes out at once. No tick comes in the first 2 seconds, so the online line goes ahead
// of the member list, which would take the refusal for its own answer. Hypixel refused the online
// line as a repeat, which tells nothing about the account, and has not answered the member list
// yet, so the standing is not known. The wall clock starts a second early, so the core is ready
// 2 seconds after the wall clock of the settings.
pub(super) fn connected_core_with(start: impl Start) -> (Core, Instant) {
    let (settings, kept, random) = start.start();
    let wall_start = settings.wall_start() - Duration::from_secs(1);
    let mut core = core_from((settings.with_wall_start(wall_start), kept, random));
    let start = Instant::now();
    core.handle(Event::Connected(Side::Minecraft), start);
    core.handle(Event::Tick, start + Duration::from_secs(2));
    core.handle(line(REPEAT), start + Duration::from_secs(2));
    core.handle(Event::Tick, start + Duration::from_millis(2500));
    (core, start + Duration::from_secs(3))
}

// The adapter has sent the bot's access, with Manage Roles and Manage Nicknames, so role sync
// knows whom it can rename.
pub(super) fn core_with_bot_access(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = connected_core_with(start);
    core.handle(bot_has_role_sync_permissions(), now);
    (core, now)
}

pub(super) fn bot_has_role_sync_permissions() -> Event {
    bot_access(BotAccess {
        manage_roles: true,
        manage_nicknames: true,
        ..BotAccess::default()
    })
}

// Steve is a Member, and the officer role gives ranks up to Officer, so officers change his
// rank once read_ranks read the member list.
pub(super) fn ranked_kept() -> Kept {
    let names = [
        (STEVE, "Steve"),
        (members_page::BRIDGE_ACCOUNT, "TIDEWATERRRRRRRR"),
    ];
    Kept {
        player_names: names
            .into_iter()
            .map(|(uuid, name)| PlayerName {
                uuid,
                name: name.into(),
                at: wall(0),
            })
            .collect(),
        role_permissions: vec![RolePermissions {
            role: NonZeroU64::new(OFFICER_ROLE).unwrap(),
            commands: Vec::new(),
            turned_off: Vec::new(),
            rank_ceiling: Some("Officer".into()),
        }],
        ..Kept::default()
    }
}

pub(super) fn read_ranks(core: &mut Core, now: Instant) {
    core.handle(slash("list", 9, "t0"), now);
    let list = members_page::list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(""),
        line("                             -- Officer --"),
        line(""),
        line("                             -- Member --"),
        members_page::listed("[VIP] Steve ●  ", &[true]),
    ]);
    members_page::feed(core, list, now);
}

// Like ready_core_with, after read_ranks answered the login's member list, the read of the
// permissions listed them all, and the guild info came, once they leave room for the next line
// to the game. The core is ready 3 seconds after the wall clock of the settings.
pub(super) fn ranked_core_with(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = ready_core_with(wall_clock_earlier(start));
    read_ranks(&mut core, now);
    all_permissions(&mut core, now);
    let settled = guild_info_answered(&mut core, now);
    (core, settled)
}
