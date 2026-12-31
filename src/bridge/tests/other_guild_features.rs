// What the bridge does on its own while no admin confirmed the other guild.
use super::account_leaves::KICKED;
use super::auto_ranks::rule;
use super::bans::ban;
use super::join_dates::mojang_finds;
use super::join_requests::polarblunk_request;
use super::members_page::{BRIDGE_ACCOUNT, fetches, four_members};
use super::offers::offer;
use super::old_name_bridge::guild_named;
use super::old_name_roles::NOTHING;
use super::other_guild::{
    CONFIRM, World, all_records, changes, confirmed, cut, list_of_guild, moved, no_records,
    other_guild, role_syncs, sent,
};
use super::other_guild_commands::{MUST_CONFIRM, NOT_WHOLE, answers};
use super::panel::member_press;
use super::player_links::{directory_knows, link, press};
use super::roles::synced_settings;
use super::top_week::top;
use super::waitlist::{SIGN_UP_CHANNEL, sign_up_access, sign_up_ref, state};
use super::*;

fn posted(actions: &[Action]) -> Vec<String> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::PostCard { card, .. } => Some(card.sections.join("\n")),
            Action::Post {
                post: Post::Card { card, .. },
                ..
            } => Some(card.sections.join("\n")),
            _ => None,
        })
        .collect()
}

#[test]
fn an_old_member_who_joins_the_other_guild_and_is_kicked_there_loses_nothing() {
    let settings = synced_settings().0.with_welcome(true);
    let mut world = World::with(settings, "other-guild-old-member");
    moved(&mut world);
    for (line, shown) in [
        ("[VIP] Steve joined the guild!", "joined the guild!"),
        (
            "[VIP] Steve was promoted from Member to Officer",
            "was promoted",
        ),
        (
            "[VIP] Steve was kicked from the guild by [VIP] Dave!",
            "was kicked",
        ),
        ("[VIP] Alex left the guild!", "left the guild!"),
    ] {
        let mut actions = world.line(line);
        actions.extend(world.wait(3));
        let posts = posted(&actions);
        assert!(
            matches!(posts.as_slice(), [post] if post.contains(shown)),
            "{line}: {actions:?}"
        );
        assert_eq!(role_syncs(&actions), Vec::<&MemberSync>::new(), "{line}");
        assert_eq!(sent(&actions), NOTHING, "{line}");
        assert_eq!(world.records(), all_records(), "{line}");
    }
    confirmed(&mut world);
    assert_eq!(world.records(), no_records());
    world.next_list(other_guild());
    world.line("[VIP] Steve joined the guild!");
    assert_ne!(world.records(), no_records());
}

const DAY: u64 = 86_400;

// Whether one of the lines goes to Hypixel.
fn sends(actions: &[Action], start: &str) -> bool {
    sent(actions).iter().any(|line| line.starts_with(start))
}

// Steve and Alex are members, and PolarBlunk is linked and outside both guilds.
fn with_polarblunk(settings: Settings, more: Vec<Part>, name: &str) -> World {
    let mut parts = vec![
        Part::Links(vec![
            link(7, "Steve"),
            link(8, "Alex"),
            link(9, "PolarBlunk"),
        ]),
        Part::PlayerNames(changes(directory_knows(&["PolarBlunk"]))),
    ];
    parts.extend(more);
    World::keeping(settings.with_lookups(false), parts, name)
}

fn requests(world: &mut World) -> Vec<Action> {
    let mut actions = world.handle(polarblunk_request());
    actions.extend(world.wait(3));
    actions
}

fn polarblunk_holds_an_offer() -> Part {
    let held = Offer {
        member: NonZeroU64::new(9).unwrap(),
        uuid: POLARBLUNK,
        ..offer(Duration::from_secs(10 * DAY), None)
    };
    Part::Waitlist(WaitlistState {
        offers: vec![held],
        ..state(&[], Some(sign_up_ref()))
    })
}

#[test]
fn the_holder_of_an_offer_gets_no_other_invite_before_the_confirmation() {
    let parts = vec![polarblunk_holds_an_offer()];
    let mut world = with_polarblunk(waitlist_settings(), parts, "other-guild-offer-press");
    moved(&mut world);
    let mut actions = world.handle(press("offer:invite", 9));
    actions.extend(world.wait(3));
    let refused = Action::Respond {
        interaction: interaction("b1"),
        response: Response::PrivateCard(answer("Waitlist", MUST_CONFIRM, RED)),
    };
    assert_eq!(actions, [refused]);
    confirmed(&mut world);
    let mut actions = world.handle(press("offer:invite", 9));
    actions.extend(world.wait(3));
    assert!(sends(&actions, "g invite "), "{actions:?}");
}

#[test]
fn a_join_request_goes_to_the_officers_before_the_confirmation() {
    let accepted = synced_settings().0.with_auto_accept(true);
    for (case, settings, parts) in [
        ("auto-accept", accepted, vec![]),
        (
            "offer",
            waitlist_settings(),
            vec![polarblunk_holds_an_offer()],
        ),
    ] {
        let mut world = with_polarblunk(settings, parts, &format!("other-guild-{case}"));
        moved(&mut world);
        let actions = requests(&mut world);
        assert_eq!(sent(&actions), NOTHING, "{case}");
        assert_eq!(posted(&actions).len(), 1, "{case}: {actions:?}");
        confirmed(&mut world);
        assert!(sends(&requests(&mut world), "g accept "), "{case}");
    }
}

fn waitlist_settings() -> Settings {
    let channel = NonZeroU64::new(SIGN_UP_CHANNEL);
    synced_settings().0.with_waitlist_channel(channel)
}

#[test]
fn a_free_slot_of_the_other_guild_goes_to_nobody_before_the_confirmation() {
    let mut world = with_polarblunk(waitlist_settings(), vec![], "other-guild-slots");
    world.handle(sign_up_access(true));
    moved(&mut world);
    let mut actions = world.handle(press("waitlist:join", 9));
    actions.extend(world.wait(3));
    world.now += Duration::from_secs(2 * 3_600);
    actions.extend(world.wait(3));
    assert!(!sends(&actions, "g invite "), "{actions:?}");
    let actions = confirmed(&mut world);
    assert!(sends(&actions, "g invite "), "{actions:?}");
}

// Hypixel left the last read without an answer, and answers the next one.
fn next_read(world: &mut World, list: Vec<Event>) -> Vec<Action> {
    let mut actions = Vec::new();
    while !sends(&actions, "g members") {
        actions.extend(world.wait(1));
    }
    actions.extend(world.list(list));
    actions
}

#[test]
fn a_free_slot_after_a_login_waits_only_for_the_guild() {
    let whole = four_members as fn() -> Vec<Event>;
    let cut_list = || cut(four_members());
    for (case, waited, list) in [
        ("joined the waitlist before the list failed", 0, whole),
        ("joined it after that", 12, whole),
        (
            "joined it after that, and the next list is cut",
            12,
            cut_list,
        ),
    ] {
        let mut world = with_polarblunk(waitlist_settings(), vec![], "other-guild-login-slots");
        world.handle(sign_up_access(true));
        world.reconnect();
        let mut actions = world.wait(waited);
        actions.extend(world.handle(press("waitlist:join", 9)));
        actions.extend(world.wait(12));
        assert!(!sends(&actions, "g invite "), "{case}: {actions:?}");
        let actions = next_read(&mut world, list());
        assert!(sends(&actions, "g invite "), "{case}: {actions:?}");
    }
}

// The slots can be of the guild that the account was in when the read went out.
#[test]
fn free_slots_read_before_a_join_are_read_again() {
    let mut world = with_polarblunk(waitlist_settings(), vec![], "other-guild-early-slots");
    world.handle(sign_up_access(true));
    // The world would answer the read at once.
    let mut asked = world.core.handle(press("waitlist:join", 9), world.now);
    for _ in 0..5 {
        world.now += Duration::from_secs(1);
        asked.extend(world.core.handle(Event::Tick, world.now));
    }
    assert!(sends(&asked, "g info"), "{asked:?}");
    world.line(ACCOUNT_JOINED);
    let actions = world.line(&super::queries::INFO.join("\n"));
    assert!(!sends(&actions, "g invite "), "{actions:?}");
    let actions = world.list(four_members());
    assert!(sends(&actions, "g invite "), "{actions:?}");
}

#[test]
fn a_banned_member_of_the_other_guild_is_kicked_only_after_the_confirmation() {
    let banned = |uuid| Ban {
        uuid,
        ..ban("griefing", None)
    };
    let bans = Part::Bans(vec![banned(CARL)]);
    let mut world = with_polarblunk(synced_settings().0, vec![bans], "other-guild-ban");
    let mut actions = moved(&mut world);
    actions.extend(world.line("[VIP] Carl joined the guild!"));
    actions.extend(world.wait(3));
    assert!(!sends(&actions, "g kick "), "{actions:?}");
    assert!(sends(&confirmed(&mut world), "g kick "));
}

fn run_starts(actions: &[Action]) -> bool {
    (actions.iter()).any(|action| matches!(action, Action::Save(Part::LastRankRun(Some(_)))))
}

fn ranks_world(name: &str) -> World {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Officer", None, Some(1), None),
    ];
    let settings = synced_settings().0.with_auto_ranks(true);
    let mut world = World::keeping(settings, vec![Part::RankRules(rules)], name);
    // The read of the first run.
    world.list(four_members());
    world
}

#[test]
fn automatic_ranks_run_only_after_the_confirmation() {
    let mut world = ranks_world("other-guild-ranks");
    moved(&mut world);
    world.now += Duration::from_secs(2 * DAY);
    let actions = world.wait(5);
    assert!(!run_starts(&actions), "{actions:?}");
    assert!(run_starts(&confirmed(&mut world)));
}

#[test]
fn a_run_of_automatic_ranks_stops_when_the_account_moves_and_starts_again_later() {
    let mut world = ranks_world("other-guild-running-ranks");
    world.now += Duration::from_secs(2 * DAY);
    assert!(run_starts(&world.handle(Event::Tick)));
    world.line(KICKED);
    let mut actions = world.line(ACCOUNT_JOINED);
    // The read of the run, which went out before the kick, and the read of the join.
    for event in other_guild() {
        actions.extend(world.handle(event));
    }
    actions.extend(world.list(other_guild()));
    assert!(!sends(&actions, "g setrank "), "{actions:?}");
    assert!(!run_starts(&actions), "{actions:?}");
    assert!(run_starts(&confirmed(&mut world)));
}

fn guild_saves(actions: &[Action]) -> usize {
    (actions.iter())
        .filter(|action| {
            matches!(
                action,
                Action::Save(Part::JoinDates(_) | Part::GuildRanks(_))
            )
        })
        .count()
}

// The purge page reads the guild, and Hypixel answers with the guild of the bridge account.
fn guild_data_read(world: &mut World) -> Vec<Action> {
    world.now += Duration::from_secs(2 * 3_600);
    let opened = world.handle(member_press("open:purge", &[], &[ADMIN_ROLE], false, "t1"));
    assert!(
        fetches(&opened).contains(&&Fetch::Guild(BRIDGE_ACCOUNT)),
        "{:?} {opened:?}",
        world.now
    );
    world.handle(guild_named("MyGuild", &[BRIDGE_ACCOUNT, STEVE, CARL]))
}

#[test]
fn the_guild_data_of_the_other_guild_counts_only_after_the_confirmation() {
    let mut world = World::new("other-guild-data");
    moved(&mut world);
    let records = world.store.kept(wall(2)).unwrap().join_dates;
    assert_eq!(guild_saves(&guild_data_read(&mut world)), 0);
    assert_eq!(world.store.kept(wall(2)).unwrap().join_dates, records);
    // The page asked for a list too, which doesn't come.
    world.wait(12);
    confirmed(&mut world);
    assert_ne!(guild_saves(&guild_data_read(&mut world)), 0);

    // Before the first list after a start, only the name can tell.
    let mut world = World::new("other-guild-early-data").restart();
    assert_eq!(guild_saves(&guild_data_read(&mut world)), 0);
}

// The Hypixel API answered, so the bridge treats it as working after the confirmation.
#[test]
fn the_guild_data_of_the_other_guild_is_no_failed_read() {
    let mut world = World::new("other-guild-top-week");
    moved(&mut world);
    top(&mut world.core, "week", "t1", world.now);
    let refused = world.handle(guild_named("MyGuild", &[BRIDGE_ACCOUNT, CARL]));
    assert_eq!(answers(&refused), [MUST_CONFIRM]);
    confirmed(&mut world);
    world.wait(10);
    let mut actions = top(&mut world.core, "week", "t2", world.now);
    actions.extend(world.handle(guild_named("MyGuild", &[BRIDGE_ACCOUNT, CARL])));
    let shown = answers(&actions).join("\n");
    assert!(shown.contains("The guild data is from"), "{actions:?}");
}

#[test]
fn top_week_says_that_the_lists_of_the_confirmed_guild_are_cut() {
    let mut world = World::new("other-guild-top-week-cut");
    moved(&mut world);
    world.handle(super::other_guild::press(CONFIRM, ADMIN_ROLE));
    world.list(cut(other_guild()));
    top(&mut world.core, "week", "t1", world.now);
    let refused = world.handle(guild_named("MyGuild", &[BRIDGE_ACCOUNT, CARL]));
    assert_eq!(answers(&refused), [NOT_WHOLE]);
}

#[test]
fn no_anniversary_goes_to_the_chat_of_the_other_guild() {
    // The members joined on 2023-07-22.
    let anniversary = Duration::from_secs(1_721_646_000 - 1_700_000_000);
    let mut world = World::new("other-guild-anniversary");
    moved(&mut world);
    world.now += anniversary;
    let actions = world.wait(5);
    assert_eq!(world.records(), all_records());
    assert!(!sends(&actions, "gc "), "{actions:?}");
}

// The guild info went out in the old guild, and its answer comes in the other one.
#[test]
fn slots_that_were_asked_for_before_the_move_go_to_nobody() {
    let mut world = with_polarblunk(waitlist_settings(), vec![], "other-guild-late-slots");
    world.handle(sign_up_access(true));
    let asked = world
        .core
        .handle(press("waitlist:join", 9), world.now + DAY_AND_MORE);
    assert_eq!(sent(&asked), ["g info"]);
    world.now += DAY_AND_MORE;
    world.line(KICKED);
    let mut actions = world.line(ACCOUNT_JOINED);
    actions.extend(world.line(&super::queries::INFO.join("\n")));
    actions.extend(world.wait(3));
    let offers = |action: &Action| matches!(action, Action::Post { .. });
    assert!(!actions.iter().any(offers), "{actions:?}");
}

const DAY_AND_MORE: Duration = Duration::from_secs(DAY + 60);

#[test]
fn a_banned_player_who_joined_before_the_move_is_not_kicked_after_it() {
    let bans = Part::Bans(vec![Ban {
        uuid: POLARBLUNK,
        ..ban("griefing", None)
    }]);
    let settings = synced_settings().0;
    let mut world = World::keeping(settings, vec![bans], "other-guild-late-ban");
    world.line("[MVP+] PolarBlunk joined the guild!");
    moved(&mut world);
    let mojang = fetched(
        Fetch::UuidOfName("polarblunk".into()),
        super::player_links::MOJANG_POLARBLUNK,
    );
    let actions = world.handle(mojang);
    let alerts = |action: &Action| matches!(action, Action::Alert { .. });
    assert!(!actions.iter().any(alerts), "{actions:?}");
}

#[test]
fn a_banned_player_whom_a_failed_list_saved_is_kicked_by_the_next_one() {
    let members = ["Steve", "Alex", "Bob", "PolarBlunk"];
    let listed = || list_of_guild("Quiet Harbor Lanterns", &members);
    for (case, before, after, cut_first) in [
        ("the lookup ends before the list fails", 0, 12, false),
        ("the lookup ends after it", 12, 0, false),
        ("the next list is cut", 12, 0, true),
    ] {
        let bans = Part::Bans(vec![Ban {
            uuid: POLARBLUNK,
            ..ban("griefing", None)
        }]);
        let mut world = World::keeping(synced_settings().0, vec![bans], "other-guild-saved-ban");
        world.line("[MVP+] PolarBlunk joined the guild!");
        world.reconnect();
        let mut actions = world.wait(before);
        actions.extend(world.handle(mojang_finds("PolarBlunk", POLARBLUNK)));
        actions.extend(world.wait(after));
        if cut_first {
            actions.extend(next_read(&mut world, cut(listed())));
        }
        assert!(!sends(&actions, "g kick "), "{case}: {actions:?}");
        let actions = next_read(&mut world, listed());
        assert!(sends(&actions, "g kick "), "{case}: {actions:?}");
        world.line("You do not have permission to do this!");
        let actions = world.next_list(listed());
        assert!(!sends(&actions, "g kick "), "{case}: {actions:?}");
    }
}

// The list was on its way when the account was kicked.
#[test]
fn a_list_from_before_a_leave_kicks_nobody_and_the_next_one_does() {
    let listed = || {
        list_of_guild(
            "Quiet Harbor Lanterns",
            &["Steve", "Alex", "Bob", "PolarBlunk"],
        )
    };
    let bans = Part::Bans(vec![Ban {
        uuid: POLARBLUNK,
        ..ban("griefing", None)
    }]);
    let mut world = World::keeping(synced_settings().0, vec![bans], "other-guild-leave-ban");
    world.line("[MVP+] PolarBlunk joined the guild!");
    world.reconnect();
    world.wait(12);
    world.handle(mojang_finds("PolarBlunk", POLARBLUNK));
    let mut actions = Vec::new();
    while !sends(&actions, "g members") {
        actions.extend(world.wait(1));
    }
    actions.extend(world.line(KICKED));
    actions.extend(world.list(listed()));
    assert!(!sends(&actions, "g kick "), "{actions:?}");
    let mut actions = world.line(ACCOUNT_JOINED);
    actions.extend(world.list(listed()));
    assert!(sends(&actions, "g kick "), "{actions:?}");
}

// The line between the join of the account and its first member list can be of either guild.
#[test]
fn a_leave_before_the_first_list_of_a_new_guild_takes_nothing() {
    let mut world = World::new("other-guild-early-leave");
    world.line(KICKED);
    world.line(ACCOUNT_JOINED);
    let actions = world.line("[VIP] Steve left the guild!");
    assert_eq!(role_syncs(&actions), Vec::<&MemberSync>::new());
    assert_eq!(world.records(), all_records());
}
