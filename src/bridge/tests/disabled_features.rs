use super::auto_accept::{NO_INVITES, accepts, auto_accept, steve_requests};
use super::auto_links::id;
use super::auto_rank_runs::{logged_in, on, read};
use super::auto_ranks::rule;
use super::bans::{ban, core_with_ban};
use super::feature_permissions::{channels, page};
use super::join_requests::{JOINED, REQUEST};
use super::offers::core_with_offer;
use super::panel::{member_press, panel_of, panel_press, text};
use super::waitlist::SIGN_UP_CHANNEL;
use super::*;

// A disabled feature, from the step that withholds its need to the step that grants it.
struct Gated {
    page: &'static str,
    line: &'static str,
    // The title of the setting whose row shows the line, or None for a feature of the whole page.
    under: Option<&'static str>,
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
    panel_press(&format!("check_again:{page}"), &[], "b1")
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

const GATED: [Gated; 13] = [
    Gated {
        page: "channels",
        line: "> ⚠️ **The guild channel is off** until the bot can view and post in <#42>.",
        under: Some("Guild channel"),
        withheld: || withheld_channel((settings(), ranked_kept()), 42),
        grant: || channels(&[(42, true)]),
        runs: |core, _, _| posts_in(&relay(core, line("Guild > Steve [Member]: hi")), 42),
    },
    Gated {
        page: "channels",
        line: "> ⚠️ **The officer channel is off** until the bot can view and post in <#43>.",
        under: Some("Officer channel"),
        withheld: || withheld_channel((settings(), ranked_kept()), 43),
        grant: || channels(&[(43, true)]),
        runs: |core, _, _| posts_in(&relay(core, line("Officer > Steve [Member]: hi")), 43),
    },
    Gated {
        page: "channels",
        line: "> ⚠️ **Guild notifications are off** until the bot can view and post in <#44>.",
        under: Some("Guild notifications"),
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
        page: "channels",
        line: "> ⚠️ **The log channel is off** until the bot can view and post in <#45>.",
        under: Some("Log"),
        withheld: || withheld_channel((settings(), ranked_kept()), 45),
        grant: || channels(&[(45, true)]),
        runs: |_, actions, _| {
            actions.iter().any(|action| matches!(
                action,
                Action::Alert { channel: Some(LOG_CHANNEL), card, .. } if card.sections[0].starts_with("**Bridge status**\n")
            ))
        },
    },
    Gated {
        page: "joining",
        line: "> ⚠️ **Waitlist is off** until the bot can view and post in <#50>.",
        under: Some("Waitlist"),
        withheld: || {
            let (mut core, now) = ready_core();
            core.handle(channels(&[(SIGN_UP_CHANNEL, false)]), now);
            core.handle(
                member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
                now,
            );
            let channel = SIGN_UP_CHANNEL.to_string();
            let set = panel_press("set:joining.waitlist_channel", &[&channel], "b1");
            let actions = core.handle(set, now);
            (core, now, actions)
        },
        grant: || channels(&[(SIGN_UP_CHANNEL, true)]),
        runs: |_, actions, _| posts_in(&actions, SIGN_UP_CHANNEL),
    },
    Gated {
        page: "roles",
        line: "> ⚠️ **Role sync is off** until the bot has Manage Roles.",
        under: None,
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
                .any(|action| matches!(action, Action::SyncRoles(sync) if sync.add == [id(31)]))
        },
    },
    Gated {
        page: "chat_look",
        line: "> ⚠️ **Posting as the player is off** until the bot has Manage Webhooks in <#43>.",
        under: Some("Chat look"),
        withheld: || {
            let start = synced(settings().with_chat_look(ChatLook::AsPlayer));
            let (mut core, now) = ranked_core_with(start);
            let withheld = with_access(BotAccess {
                channel_permissions: [(
                    (OFFICER_CHANNEL, ChannelPermission::ManageWebhooks),
                    false,
                )]
                .into(),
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
        page: "chat_look",
        line: "> ⚠️ **The embed look is off** until the bot has Embed Links in <#42>.",
        under: Some("Chat look"),
        withheld: || {
            let start = (settings().with_chat_look(ChatLook::Embed), ranked_kept());
            let (mut core, now) = ranked_core_with(start);
            let withheld = with_access(BotAccess {
                channel_permissions: [((GUILD_CHANNEL, ChannelPermission::EmbedLinks), false)]
                    .into(),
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
                        Action::PostChat(ChatPost {
                            lines: RelayedLines::Embeds(_),
                            ..
                        })
                    )
                })
        },
    },
    Gated {
        page: "nicknames",
        line: "> ⚠️ **Nickname sync is off** until the bot has Manage Nicknames.",
        under: Some("Nickname sync"),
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
                matches!(
                    action,
                    Action::SyncRoles(MemberSync { nickname: Some(name), .. })
                        if name == "Steve"
                )
            })
        },
    },
    Gated {
        page: "joining",
        line: "> ⚠️ **Auto-accept is off** until the bridge account's rank has Invite members. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.",
        under: Some("Auto-accept"),
        withheld: || {
            let (mut core, now) = settled_core_with(auto_accept(0));
            steve_requests(&mut core, now);
            let actions = core.handle(line(NO_INVITES), now);
            (core, now + Duration::from_secs(60), actions)
        },
        grant: || check_again("joining"),
        runs: |core, _, now| {
            let request = core.handle(line(REQUEST), now);
            accepts(&sent(core, request, now))
        },
    },
    Gated {
        page: "joining",
        line: "> ⚠️ **Waitlist is off** until the bridge account's rank has Invite members. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.",
        under: Some("Waitlist"),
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
        line: "> ⚠️ **Kicking banned players is off** until the bridge account's rank has Kick Members. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.",
        under: None,
        withheld: || {
            let (mut core, now) = core_with_ban(ban("griefing", None));
            feed_online_list(&mut core, now);
            all_permissions(&mut core, now);
            core.handle(line(JOINED), now);
            core.handle(super::bans::steve(), now);
            let kicked = guild_info_answered(&mut core, now);
            core.handle(Event::Tick, kicked);
            let refusal = "You do not have permission to kick people from the guild!";
            let actions = core.handle(line(refusal), kicked);
            (core, kicked, actions)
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
        line: "> ⚠️ **Automatic ranks are off** until the bridge account's rank has Change ranks. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.",
        under: Some("Automatic ranks"),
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

fn block_text(block: &Block) -> Option<&str> {
    match block {
        Block::Text(text) | Block::Section { text, .. } => Some(text),
        _ => None,
    }
}

// Whether the page shows the line once: right under the page's heading, or on its own line under
// the setting's row, whose title then starts with ⚠️.
fn placed(panel: &Panel, gated: &Gated) -> bool {
    let line = gated.line;
    let Some(at) = panel
        .blocks
        .iter()
        .position(|block| block_text(block).is_some_and(|text| text.contains(line)))
    else {
        return false;
    };
    let shown = block_text(&panel.blocks[at]).unwrap_or_default();
    text(panel).matches(line).count() == 1
        && match gated.under {
            None => at == 1 && shown.lines().any(|shown| shown == line),
            Some(title) => {
                let row = panel.blocks[..at].iter().rev().find_map(block_text);
                row.is_some_and(|row| row.starts_with(&format!("**⚠️ {title}**")))
                    && shown.lines().any(|shown| shown == line)
            }
        }
}

#[test]
fn each_disabled_feature_shows_on_its_page_and_runs_once_it_gets_what_it_needs() {
    for gated in &GATED {
        let (mut core, now, withheld) = (gated.withheld)();
        let opened = core.handle(
            member_press(
                &format!("open:{}", gated.page),
                &[],
                &[ADMIN_ROLE],
                false,
                "t9",
            ),
            now,
        );
        let panel = panel_of(&opened);
        assert!(placed(panel, gated), "{}: {panel:#?}", gated.line);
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

#[test]
fn a_disabled_settings_title_shows_the_warning_mark() {
    let (mut core, now, _) = withheld_channel((settings(), ranked_kept()), 42);
    super::marks::list_marks(&mut core, now);
    let shown = page(&mut core, "channels", now);
    assert!(shown.contains("**<:warning:"), "{shown}");
    assert!(!shown.contains("**⚠️ Guild channel**"), "{shown}");
}

#[test]
fn a_deleted_guild_channel_relays_nothing_and_says_it_was_deleted() {
    let (mut core, now) = ranked_core_with((settings(), ranked_kept()));
    page(&mut core, "overview", now);
    let without_guild_channel = BotAccess {
        channels: [(OFFICER_CHANNEL, true), (LOG_CHANNEL, true)].into(),
        ..BotAccess::default()
    };
    core.handle(access_on(SERVER, without_guild_channel), now);
    assert_eq!(relay(&mut core, line("Guild > Steve [Member]: hi")), []);
    let overview = page(&mut core, "overview", now);
    assert!(
        overview.contains(
            "↳ ⚠️ **The guild channel is off** because the channel was deleted. Pick a new one."
        ),
        "{overview}"
    );
}

// Discord refuses a file from a bot without Attach Files, and the large head is a file.
#[test]
fn the_large_head_shows_as_off_only_while_the_card_look_needs_attach_files() {
    let card = |head| {
        settings()
            .with_chat_look(ChatLook::Card)
            .with_card_head(head)
    };
    let large = || card(HeadSize::Large);
    let cases = [
        ("large heads", large(), false, true),
        ("with Attach Files", large(), true, false),
        ("small heads", card(HeadSize::Small), false, false),
        ("no heads", card(HeadSize::Off), false, false),
        (
            "the embed look",
            large().with_chat_look(ChatLook::Embed),
            false,
            false,
        ),
        (
            "the look as the player",
            large().with_chat_look(ChatLook::AsPlayer),
            false,
            false,
        ),
    ];
    let line = "⚠️ **The large head is off** until the bot has Attach Files in <#43>.";
    for (case, settings, granted, problem) in cases {
        let (mut core, now) = ranked_core_with((settings, ranked_kept()));
        let access = with_access(BotAccess {
            channel_permissions: [((OFFICER_CHANNEL, ChannelPermission::AttachFiles), granted)]
                .into(),
            ..BotAccess::default()
        });
        core.handle(access, now);
        let overview = page(&mut core, "overview", now);
        assert_eq!(
            overview.contains(&format!("↳ {line}")),
            problem,
            "{case}: {overview}"
        );
        let shown = page(&mut core, "chat_look", now);
        assert_eq!(
            shown.contains(&format!("\n> {line}\n")),
            problem,
            "{case}: {shown}"
        );
        assert_eq!(shown.contains("**↳ ⚠️ Head**"), problem, "{case}: {shown}");
    }
}
