use super::auto_accept::{NO_INVITES, accepts, auto_accept, steve_requests};
use super::auto_links::id;
use super::auto_rank_runs::{logged_in, on, read};
use super::auto_ranks::rule;
use super::bans::{ban, core_with_ban};
use super::join_requests::{JOINED, REQUEST};
use super::offers::core_with_offer;
use super::panel::{click, input, panel_of, text};
use super::waitlist::{EMPTY, SIGN_UP_CHANNEL, sign_up};
use super::*;

// What the adapter sends after a change on the Discord server.
fn channels(access: &[(u64, bool)]) -> Event {
    bot_access(BotAccess {
        manage_roles: true,
        manage_nicknames: true,
        channels: access
            .iter()
            .map(|&(channel, can)| (id(channel), can))
            .collect(),
        ..BotAccess::default()
    })
}

fn page(core: &mut Core, area: &str, now: Instant) -> String {
    let opened = core.handle(
        input(&format!("open:{area}"), &[], &[ADMIN_ROLE], false, "t9"),
        now,
    );
    let shown = text(panel_of(&opened));
    assert!(
        area == "overview" || !shown.starts_with("## Hybridge settings"),
        "open:{area} showed the overview: {shown}"
    );
    shown
}

#[test]
fn a_waitlist_channel_without_access_shows_disabled_and_opens_once_the_bot_can_post() {
    let (mut core, now) = ready_core();
    core.handle(channels(&[(SIGN_UP_CHANNEL, false)]), now);
    core.handle(input("open:joining", &[], &[ADMIN_ROLE], false, "t1"), now);
    let channel = SIGN_UP_CHANNEL.to_string();
    let actions = core.handle(
        click("set:joining.waitlist_channel", &[&channel], "b1"),
        now,
    );
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Post { .. })),
        "{actions:?}"
    );
    assert!(
        text(panel_of(&actions))
            .contains("Waitlist is off until the bot can view and post in <#50>."),
        "{actions:?}"
    );
    let granted = untagged(core.handle(channels(&[(SIGN_UP_CHANNEL, true)]), now));
    assert!(
        granted.contains(&untagged_post(Post::Card {
            channel: id(SIGN_UP_CHANNEL),
            card: sign_up(EMPTY, "Nobody is waiting."),
        })),
        "{granted:?}"
    );
    assert!(!page(&mut core, "joining", now).contains("is off until"));
}

#[test]
fn a_page_with_a_disabled_feature_turns_yellow() {
    let (mut core, now) =
        ready_core_with(settings().with_waitlist_channel(Some(id(SIGN_UP_CHANNEL))));
    core.handle(channels(&[(SIGN_UP_CHANNEL, false)]), now);
    let open = |core: &mut Core, area: &str| {
        let opened = core.handle(
            input(&format!("open:{area}"), &[], &[ADMIN_ROLE], false, "t9"),
            now,
        );
        panel_of(&opened).clone()
    };
    let joining = open(&mut core, "joining");
    assert!(
        text(&joining).contains("Waitlist is off until the bot can view and post in <#50>."),
        "{joining:?}"
    );
    assert_eq!(joining.color, YELLOW);
    assert_eq!(open(&mut core, "messages").color, BLURPLE);
}

#[test]
fn a_guild_channel_without_access_relays_nothing_until_the_bot_can_post() {
    let (mut core, now) = ranked_core_with((settings(), ranked_kept()));
    core.handle(channels(&[(GUILD_CHANNEL.get(), false)]), now);
    let hi = || line("Guild > Steve [Member]: hi");
    assert_eq!(relay(&mut core, hi()), []);
    let overview = page(&mut core, "overview", now);
    assert!(overview.contains("🔴 Guild chat is off\n"), "{overview}");
    assert!(
        overview.contains("The guild channel is off until the bot can view and post in <#42>."),
        "{overview}"
    );
    core.handle(channels(&[(GUILD_CHANNEL.get(), true)]), now);
    assert_ne!(relay(&mut core, hi()), []);
}

#[test]
fn a_log_channel_without_access_gets_nothing_and_gets_the_status_card_once_the_bot_can_post() {
    let (mut core, now) = ready_core();
    core.handle(channels(&[(LOG_CHANNEL.get(), false)]), now);
    let problem = core.handle(
        Event::Problem("Hypixel kicked the bridge account.".into()),
        now,
    );
    let Action::Alert { card, .. } = alert("Hypixel kicked the bridge account.", RED) else {
        unreachable!("an alert");
    };
    assert_eq!(
        problem,
        [Action::Alert {
            channel: None,
            card
        }]
    );
    let granted = core.handle(channels(&[(LOG_CHANNEL.get(), true)]), now);
    assert!(
        granted.iter().any(|action| matches!(
            action,
            Action::Alert { channel: Some(LOG_CHANNEL), card } if card.sections[0].starts_with("**Bridge status**\n")
        )),
        "{granted:?}"
    );
    let again = core.handle(channels(&[(LOG_CHANNEL.get(), true)]), now);
    assert_eq!(again, []);
}

// A disabled feature, from the step that withholds its need to the step that grants it.
struct Gated {
    page: &'static str,
    line: &'static str,
    // The core with the feature on, the time to go on at, and the actions of the step that
    // withheld the need.
    withheld: fn() -> (Core, Instant, Vec<Action>),
    grant: fn() -> Event,
    // Whether the feature ran in the actions of the last step, or runs now.
    runs: fn(&mut Core, Vec<Action>, Instant) -> bool,
}

fn with_access(access: BotAccess) -> Event {
    bot_access(BotAccess {
        manage_roles: true,
        manage_nicknames: true,
        ..access
    })
}

fn posts_in(actions: &[Action], channel: u64) -> bool {
    actions.iter().any(|action| match action {
        Action::PostChat(post) => post.channel == id(channel),
        Action::PostCard { channel: to, .. }
        | Action::Post {
            post: Post::Card { channel: to, .. },
            ..
        } => *to == id(channel),
        Action::Post {
            post: Post::Chat(post),
            ..
        } => post.channel == id(channel),
        _ => false,
    })
}

fn withheld_channel(start: (Settings, Kept), channel: u64) -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = ranked_core_with(start);
    let actions = core.handle(channels(&[(channel, false)]), now);
    (core, now, actions)
}

fn check_again(page: &str) -> Event {
    click(&format!("check_again:{page}"), &[], "b1")
}

fn synced(settings: Settings) -> (Settings, Kept) {
    (
        settings,
        Kept {
            links: vec![super::auto_links::link(7, "Steve")],
            player_names: super::auto_links::directory_knows(&["Steve"]),
            ..Kept::default()
        },
    )
}

fn sent(core: &mut Core, actions: Vec<Action>, now: Instant) -> Vec<Action> {
    sends_over_time(core, actions, now)
}

const INFO: &str = "g info";

const GATED: [Gated; 12] = [
    Gated {
        page: "channels",
        line: "The guild channel is off until the bot can view and post in <#42>.",
        withheld: || withheld_channel((settings(), ranked_kept()), 42),
        grant: || channels(&[(42, true)]),
        runs: |core, _, _| posts_in(&relay(core, line("Guild > Steve [Member]: hi")), 42),
    },
    Gated {
        page: "channels",
        line: "The officer channel is off until the bot can view and post in <#43>.",
        withheld: || withheld_channel((settings(), ranked_kept()), 43),
        grant: || channels(&[(43, true)]),
        runs: |core, _, _| posts_in(&relay(core, line("Officer > Steve [Member]: hi")), 43),
    },
    Gated {
        page: "channels",
        line: "Guild notifications are off until the bot can view and post in <#44>.",
        withheld: || {
            let start = settings().with_notification_channel(Some(OTHER_CHANNEL));
            withheld_channel((start, ranked_kept()), 44)
        },
        grant: || channels(&[(44, true)]),
        runs: |core, _, _| {
            let promoted = line("[VIP] Steve was promoted from Member to Officer");
            posts_in(&after_the_wait(core, promoted, Instant::now()), 44)
        },
    },
    Gated {
        page: "bridge_topic",
        line: "The log channel is off until the bot can view and post in <#45>.",
        withheld: || withheld_channel((settings(), ranked_kept()), 45),
        grant: || channels(&[(45, true)]),
        runs: |_, actions, _| {
            actions.iter().any(|action| matches!(
                action,
                Action::Alert { channel: Some(LOG_CHANNEL), card } if card.sections[0].starts_with("**Bridge status**\n")
            ))
        },
    },
    Gated {
        page: "joining",
        line: "Waitlist is off until the bot can view and post in <#50>.",
        withheld: || {
            let (mut core, now) = ready_core();
            core.handle(channels(&[(SIGN_UP_CHANNEL, false)]), now);
            core.handle(input("open:joining", &[], &[ADMIN_ROLE], false, "t1"), now);
            let channel = SIGN_UP_CHANNEL.to_string();
            let set = click("set:joining.waitlist_channel", &[&channel], "b1");
            let actions = core.handle(set, now);
            (core, now, actions)
        },
        grant: || channels(&[(SIGN_UP_CHANNEL, true)]),
        runs: |_, actions, _| posts_in(&actions, SIGN_UP_CHANNEL),
    },
    Gated {
        page: "roles",
        line: "Give the bot Manage Roles to turn on role sync.",
        withheld: || {
            let (mut core, now) =
                connected_core_with(synced(settings().with_verified_role(Some(id(31)))));
            let withheld = BotAccess {
                manage_nicknames: true,
                ..BotAccess::default()
            };
            let actions = core.handle(bot_access(withheld), now);
            (core, now, actions)
        },
        grant: || with_access(BotAccess::default()),
        runs: |_, actions, _| {
            actions
                .iter()
                .any(|action| matches!(action, Action::SyncRoles { add, .. } if add == &[id(31)]))
        },
    },
    Gated {
        page: "messages",
        line: "Give the bot Manage Webhooks in <#43> to use the chat style.",
        withheld: || {
            let start = synced(settings().with_chat_style(ChatStyle::Player));
            let (mut core, now) = ranked_core_with(start);
            let withheld = with_access(BotAccess {
                webhooks: [(OFFICER_CHANNEL, false)].into(),
                ..BotAccess::default()
            });
            let actions = core.handle(withheld, now);
            (core, now, actions)
        },
        grant: || with_access(BotAccess::default()),
        runs: |core, _, _| {
            relay(core, line("Guild > Steve [Member]: hi"))
                .iter()
                .any(|action| {
                    matches!(
                        action,
                        Action::Post {
                            post: Post::Chat(ChatPost {
                                lines: RelayedLines::Player { .. },
                                ..
                            }),
                            ..
                        }
                    )
                })
        },
    },
    Gated {
        page: "nicknames",
        line: "Give the bot Manage Nicknames to turn on nickname sync.",
        withheld: || {
            let (mut core, now) = connected_core_with(synced(settings().with_sync_nicknames(true)));
            let actions = core.handle(
                bot_access(BotAccess {
                    manage_roles: true,
                    ..BotAccess::default()
                }),
                now,
            );
            (core, now, actions)
        },
        grant: || with_access(BotAccess::default()),
        runs: |_, actions, _| {
            actions.iter().any(|action| {
                matches!(action, Action::SyncRoles { nickname: Some(name), .. } if name == "Steve")
            })
        },
    },
    Gated {
        page: "joining",
        line: "Give the bridge account Invite members in `/g permissions` to turn on auto-accept.",
        withheld: || {
            let (mut core, now) = connected_core_with(auto_accept(0));
            core.handle(account_login("KRISTIAAAAAAAAAN"), now);
            steve_requests(&mut core, now);
            let actions = core.handle(line(NO_INVITES), now);
            (core, now + Duration::from_secs(60), actions)
        },
        grant: || check_again("joining"),
        runs: |core, _, now| accepts(&core.handle(line(REQUEST), now)),
    },
    Gated {
        page: "joining",
        line: "Give the bridge account Invite members in `/g permissions` to turn on the waitlist.",
        withheld: || {
            let (mut core, now) = core_with_offer();
            let later = now + Duration::from_secs(2);
            core.handle(line(NO_INVITES), later);
            let left = core.handle(line("[VIP] Alex left the guild!"), later);
            (core, later, left)
        },
        grant: || check_again("joining"),
        runs: |core, actions, now| {
            sent(core, actions, now).contains(&Action::SendInGame(INFO.into()))
        },
    },
    Gated {
        page: "bans",
        line: "Give the bridge account Kick Members in `/g permissions` to kick banned players.",
        withheld: || {
            let (mut core, now) = core_with_ban(ban("griefing", None));
            core.handle(line(JOINED), now);
            core.handle(super::bans::steve(), now);
            let refusal = "You do not have permission to kick people from the guild!";
            let actions = core.handle(line(refusal), now);
            (core, now, actions)
        },
        grant: || check_again("bans"),
        runs: |core, _, now| {
            let joined = core.handle(line(JOINED), now);
            sent(core, joined, now)
                .iter()
                .any(|action| matches!(action, Action::SendInGame(kick) if kick.starts_with("g kick Steve")))
        },
    },
    Gated {
        page: "auto_ranks",
        line: "Give the bridge account Change ranks in `/g permissions` to turn on automatic ranks.",
        withheld: || {
            let rules = vec![
                rule("Member", None, None, None),
                rule("Elite", Some(50_000), Some(200), None),
            ];
            let (mut core, now, started) = logged_in(on(rules));
            let (later, listed) = read(&mut core, started, now);
            sends_over_time(&mut core, listed, later);
            let refusal = "Your guild rank does not have permission to use this!";
            let refused = later + Duration::from_secs(6);
            core.handle(line(refusal), refused);
            let tried = refused + Duration::from_secs(60);
            let actions = core.handle(Event::Tick, tried);
            (core, tried, actions)
        },
        grant: || check_again("auto_ranks"),
        runs: |_, actions, _| {
            actions
                .iter()
                .any(|action| matches!(action, Action::Save(Part::LastRankRun(_))))
        },
    },
];

#[test]
fn each_disabled_feature_shows_on_its_page_and_runs_once_it_gets_what_it_needs() {
    for gated in &GATED {
        let (mut core, now, withheld) = (gated.withheld)();
        let shown = page(&mut core, gated.page, now);
        assert!(shown.contains(gated.line), "{}: {shown}", gated.line);
        assert!(
            !(gated.runs)(&mut core, withheld, now),
            "{} but the feature ran",
            gated.line
        );
        let granted = core.handle((gated.grant)(), now);
        assert!(
            (gated.runs)(&mut core, granted, now),
            "{} but the feature did not start",
            gated.line
        );
        let shown = page(&mut core, gated.page, now);
        assert!(!shown.contains(gated.line), "{}: {shown}", gated.line);
    }
}
