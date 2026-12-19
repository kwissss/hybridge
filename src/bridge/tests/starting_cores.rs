use super::*;

// What a test core starts from: its settings, the state kept from an earlier run, or both.
pub(super) trait Start {
    fn start(self) -> (Settings, Kept);
}

impl Start for Settings {
    fn start(self) -> (Settings, Kept) {
        (self, Kept::default())
    }
}

impl Start for Kept {
    fn start(self) -> (Settings, Kept) {
        (settings(), self)
    }
}

impl Start for (Settings, Kept) {
    fn start(self) -> (Settings, Kept) {
        self
    }
}

pub(super) fn core_from(start: impl Start) -> Core {
    let (settings, kept) = start.start();
    Core::new(settings, kept)
}

// The adapter's report of a login, with the bridge account's UUID.
pub(super) fn account_login(name: &str) -> Event {
    let uuid = match name {
        "KRISTIAAAAAAAAAN" => members_page::BRIDGE_ACCOUNT,
        _ => auto_links::uuid_for(name),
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
        player_names: auto_links::directory_knows(&["Steve"]),
        ..Kept::default()
    }
}

pub(super) fn ready_core_with(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = connected_core_with(start);
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("KRISTIAAAAAAAAAN"), now);
    (core, now)
}

// Like ready_core_with, once the member list showed the account in a guild and the read of its
// permissions listed them all, so no guild command waits for an answer.
pub(super) fn settled_core_with(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = ready_core_with(start);
    feed_online_list(&mut core, now);
    own_permissions::all_permissions(&mut core, now);
    (core, now + Duration::from_secs(1))
}

pub(super) fn settled_core() -> (Core, Instant) {
    settled_core_with(settings())
}

pub(super) fn connected_core() -> (Core, Instant) {
    connected_core_with(settings())
}

// The bridge account went to Limbo, sent its online line, and asked for the member list, a
// second apart, so the next send goes out at once. Hypixel has not answered the member list
// yet, so the standing is not known. The wall clock starts a second early, so the core is ready
// 2 seconds after the wall clock of the settings.
pub(super) fn connected_core_with(start: impl Start) -> (Core, Instant) {
    let (settings, kept) = start.start();
    let wall_start = settings.wall_start() - Duration::from_secs(1);
    let mut core = core_from((settings.with_wall_start(wall_start), kept));
    let start = Instant::now();
    core.handle(Event::Connected(Side::Minecraft), start);
    for second in 1..=2 {
        core.handle(Event::Tick, start + Duration::from_secs(second));
    }
    (core, start + Duration::from_secs(3))
}

// Steve is a Member, and the officer role gives ranks up to Officer, so officers change his
// rank once read_ranks read the member list.
pub(super) fn ranked_kept() -> Kept {
    let names = [
        (STEVE, "Steve"),
        (members_page::BRIDGE_ACCOUNT, "KRISTIAAAAAAAAAN"),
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
            rank_ceiling: Some("Officer".into()),
        }],
        ..Kept::default()
    }
}

pub(super) fn read_ranks(core: &mut Core, now: Instant) {
    core.handle(slash("list", 9, "t0"), now);
    let list = members_page::list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        line(""),
        line("                             -- Officer --"),
        line(""),
        line("                             -- Member --"),
        members_page::listed("[VIP] Steve ●  ", &[true]),
    ]);
    members_page::feed(core, list, now);
}

// Like ready_core_with, after read_ranks answered the login's member list and the read of the
// permissions listed them all, once that read leaves room for the next line to the game.
pub(super) fn ranked_core_with(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = ready_core_with(start);
    read_ranks(&mut core, now);
    own_permissions::all_permissions(&mut core, now);
    (core, now + Duration::from_secs(1))
}
