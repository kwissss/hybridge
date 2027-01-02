use super::invite_ranks::ranked_guild;
use super::join_requests::{NOT_LINKED, REQUEST, request_post};
use super::member_list::read_list;
use super::panel::{PANEL, member_press, panel_of, panel_press, text};
use super::player_links::{id, link, press};
use super::*;

pub(super) const SIGN_UP_CHANNEL: u64 = 50;
pub(super) const SIGN_UP_MESSAGE: u64 = 60;

pub(super) fn sign_up_ref() -> MessageRef {
    MessageRef {
        channel: id(SIGN_UP_CHANNEL),
        message: id(SIGN_UP_MESSAGE),
    }
}

pub(super) const EMPTY: &str = "⬜⬜⬜⬜⬜⬜⬜⬜⬜⬜";
pub(super) const ONE: &str = "🟩⬜⬜⬜⬜⬜⬜⬜⬜⬜";
pub(super) const TWO: &str = "🟩🟩⬜⬜⬜⬜⬜⬜⬜⬜";

pub(super) fn sign_up(bar: &str, waiting: &str) -> Card {
    Card { footnote: None,
spaced: false,
undivided_buttons: false,
        color: Some(GREEN),
        head: None,
        waits: None,
        sections: vec![
            "## ⏳ Waitlist\nThe guild is full. Press **Join** to wait for a free slot. You get a DM when it's yours.".into(),
            format!("{bar}\n{waiting}"),
            "-# You need a linked Minecraft account. Run /link first.".into(),
        ],
        buttons: sign_up_buttons(),
    }
}

fn sign_up_buttons() -> Vec<Button> {
    vec![
        Button {
            id: "waitlist:join".into(),
            label: "Join",
            kind: ButtonKind::Grey,
            emoji: None,
            disabled: false,
        },
        Button {
            id: "waitlist:leave".into(),
            label: "Leave",
            kind: ButtonKind::Red,
            emoji: None,
            disabled: false,
        },
    ]
}

pub(super) fn edited(bar: &str, waiting: &str) -> Action {
    Action::EditMessage {
        message: sign_up_ref(),
        card: sign_up(bar, waiting),
        enabled: true,
        pings: Vec::new(),
    }
}

pub(super) fn private(text: &str) -> Action {
    Action::Respond {
        interaction: interaction("b1"),
        response: Response::PrivateCard(answer("Waitlist", text, GREEN)),
    }
}

pub(super) fn refused(text: &str) -> Action {
    Action::Respond {
        interaction: interaction("b1"),
        response: Response::PrivateCard(answer("Waitlist", text, RED)),
    }
}

pub(super) fn state(queue: &[u64], sign_up: Option<MessageRef>) -> WaitlistState {
    WaitlistState {
        queue: queue.iter().map(|&member| id(member)).collect(),
        sign_up,
        offers: Vec::new(),
    }
}

pub(super) fn saved(queue: &[u64], sign_up: Option<MessageRef>) -> Action {
    Action::Save(Part::Waitlist(state(queue, sign_up)))
}

// The sign-up message is posted, and Steve (8) and Alex (9) are linked. The player directory
// knows the bridge account too, so the member list holds no pending name, which would hold the
// offers.
pub(super) fn open_waitlist() -> (Settings, Kept) {
    let mut player_names = super::player_links::directory_knows(&["Steve", "Alex"]);
    player_names.push(PlayerName {
        uuid: super::members_page::BRIDGE_ACCOUNT,
        name: "TIDEWATERRRRRRRR".into(),
        at: wall(0),
    });
    (
        settings().with_waitlist_channel(Some(id(SIGN_UP_CHANNEL))),
        Kept {
            links: vec![link(8, "Steve"), link(9, "Alex")],
            player_names,
            waitlist: state(&[], Some(sign_up_ref())),
            ..Kept::default()
        },
    )
}

#[test]
fn an_admin_opens_the_waitlist_with_a_sign_up_channel() {
    let (mut core, now) = ready_core();
    core.handle(sign_up_access(true), now);
    core.handle(
        member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let channel = SIGN_UP_CHANNEL.to_string();
    let actions = core.handle(
        panel_press("set:joining.waitlist_channel", &[&channel], "b1"),
        now,
    );
    let posted = posted(&actions, Some(sign_up_ref()));
    let actions = untagged(actions);
    assert!(
        actions.contains(&untagged_post(Post::Card {
            channel: id(SIGN_UP_CHANNEL),
            card: sign_up(EMPTY, "Nobody is waiting."),
        })),
        "{actions:?}"
    );
    assert_eq!(core.handle(posted, now), [saved(&[], Some(sign_up_ref()))]);
    let actions = core.handle(panel_press("set:joining.waitlist_channel", &[], "b2"), now);
    assert!(
        actions.contains(&Action::EditMessage {
            message: sign_up_ref(),
            card: Card {
                footnote: None,
                spaced: false,
                undivided_buttons: false,
                color: Some(RED),
                head: None,
                waits: None,
                sections: vec!["## ⏳ Waitlist\nThe waitlist is closed.".into()],
                buttons: sign_up_buttons(),
            },
            enabled: false,
            pings: Vec::new(),
        }),
        "{actions:?}"
    );
    assert!(actions.contains(&saved(&[], None)), "{actions:?}");
}

#[test]
fn a_refused_sign_up_message_alerts_the_admins() {
    let start = || {
        let mut core = core_from(settings().with_waitlist_channel(Some(id(SIGN_UP_CHANNEL))));
        let now = Instant::now();
        core.handle(Event::Tick, now);
        let post = core.handle(sign_up_access(true), now);
        (core, now, post)
    };
    let (mut core, now, post) = start();
    core.handle(
        member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(panel_press("set:joining.waitlist_channel", &[], "b1"), now);
    assert_eq!(
        core.handle(posted(&post, None), now),
        [],
        "the waitlist closed meanwhile"
    );
    let (mut core, now, post) = start();
    assert_eq!(
        core.handle(posted(&post, None), now),
        [alert(
            AlertKind::SignUpNotPosted,
            "Hybridge could not post the waitlist sign-up message in <#50>. Check that the bot can view and post in that channel.",
            RED
        )]
    );
}

#[test]
fn the_sign_up_message_is_posted_at_start_when_it_is_missing() {
    let mut core = core_from(settings().with_waitlist_channel(Some(id(SIGN_UP_CHANNEL))));
    let now = Instant::now();
    assert_eq!(without_saves(core.handle(Event::Tick, now)), []);
    assert_eq!(
        untagged(core.handle(sign_up_access(true), now)),
        [
            untagged_post(Post::Card {
                channel: id(SIGN_UP_CHANNEL),
                card: sign_up(EMPTY, "Nobody is waiting."),
            }),
            Action::SetCommands {
                server: SERVER,
                shown: true,
                raw: false,
            },
        ]
    );
    assert_eq!(core.handle(sign_up_access(true), now), []);
    let mut core = core_from(open_waitlist());
    assert_eq!(without_saves(core.handle(Event::Tick, now)), []);
}

#[test]
fn no_sign_up_message_goes_to_a_channel_the_bot_cannot_post_in() {
    let mut core = core_from(settings().with_waitlist_channel(Some(id(SIGN_UP_CHANNEL))));
    let now = Instant::now();
    core.handle(Event::Tick, now);
    assert_eq!(
        core.handle(sign_up_access(false), now),
        [Action::SetCommands {
            server: SERVER,
            shown: true,
            raw: false,
        }]
    );
}

pub(super) fn sign_up_access(can_post: bool) -> Event {
    bot_access(BotAccess {
        channels: [(id(SIGN_UP_CHANNEL), can_post)].into(),
        ..BotAccess::default()
    })
}

#[test]
fn linked_players_join_and_leave_the_queue() {
    let (mut core, now) = connected_core_with(open_waitlist());
    assert_eq!(
        core.handle(press("waitlist:join", 7), now),
        [refused(
            "You need a linked Minecraft account to join the waitlist. Run /link first."
        )]
    );
    assert_eq!(
        core.handle(press("waitlist:join", 8), now),
        [
            private("You're number 1 on the waitlist. You get a DM when a slot is yours."),
            saved(&[8], Some(sign_up_ref())),
            edited(ONE, "**1** player is waiting."),
            Action::SendInGame("g info".into()),
        ]
    );
    assert_eq!(
        core.handle(press("waitlist:join", 8), now),
        [private("You are number 1 on the waitlist.")]
    );
    core.handle(press("waitlist:join", 9), now);
    assert_eq!(
        core.handle(press("waitlist:leave", 8), now),
        [
            private("You left the waitlist."),
            saved(&[9], Some(sign_up_ref())),
            edited(ONE, "**1** player is waiting."),
        ]
    );
    assert_eq!(
        core.handle(press("waitlist:leave", 8), now),
        [refused("You are not on the waitlist.")]
    );
}

#[test]
fn a_linked_guild_member_cannot_join_the_queue() {
    let (mut core, now) = ready_core_with(open_waitlist());
    let now = read_list(&mut core, ranked_guild(), now);
    assert_eq!(
        core.handle(press("waitlist:join", 9), now),
        [refused("You are already in the guild.")]
    );
    assert_eq!(
        core.handle(press("waitlist:leave", 9), now),
        [refused("You are not on the waitlist.")]
    );
}

#[test]
fn a_closed_waitlist_takes_nobody() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = open_waitlist();
        (settings.with_waitlist_channel(None), kept)
    });
    assert_eq!(
        core.handle(press("waitlist:join", 8), now),
        [refused("The waitlist is closed.")]
    );
}

#[test]
fn the_queue_survives_a_restart() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = open_waitlist();
        (
            settings,
            Kept {
                waitlist: state(&[9], Some(sign_up_ref())),
                ..kept
            },
        )
    });
    assert_eq!(
        core.handle(press("waitlist:join", 8), now)[2],
        edited(TWO, "**2** players are waiting.")
    );
}

#[test]
fn join_requests_show_the_place_on_the_waitlist() {
    let queued = |queue: Vec<u64>, auto_accept| {
        let (settings, kept) = open_waitlist();
        (
            settings.with_auto_accept(auto_accept).with_lookups(false),
            Kept {
                waitlist: state(&queue, Some(sign_up_ref())),
                ..kept
            },
        )
    };
    let cases = [
        (
            "number 2",
            queued(vec![9, 8], false),
            known(
                request_post(
                    "Steve",
                    &["-# Linked to <@8>"],
                    "⏳ Steve is number 2 on the waitlist.",
                    true,
                ),
                STEVE,
            ),
        ),
        (
            "outside the queue, with auto-accept on",
            {
                let (settings, kept) = queued(vec![9], true);
                (
                    settings,
                    Kept {
                        links: vec![link(9, "Alex")],
                        player_names: super::player_links::directory_knows(&["Alex", "Steve"]),
                        ..kept
                    },
                )
            },
            known(
                request_post(
                    "Steve",
                    &[NOT_LINKED],
                    "⏳ Steve isn't on the waitlist, but 1 player is waiting.",
                    true,
                ),
                STEVE,
            ),
        ),
        (
            "empty queue",
            queued(vec![], true),
            Action::SendInGame(format!("g accept {STEVE}")),
        ),
    ];
    for (label, settings, expected) in cases {
        let (mut core, now) = connected_core_with(settings);
        // The login read of the guild info goes out with the first event.
        let mut actions = core.handle(line(REQUEST), now);
        actions.retain(|action| *action != Action::SendInGame("g info".into()));
        assert_eq!(untagged(actions), [expected], "{label}");
    }
}

#[test]
fn officers_see_the_queue_and_remove_a_player() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = open_waitlist();
        (
            settings,
            Kept {
                waitlist: state(&[8, 9], Some(sign_up_ref())),
                ..kept
            },
        )
    });
    let opened = core.handle(
        member_press("open:joining", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    );
    let shown = text(panel_of(&opened));
    assert!(shown.contains("**1.** <@8> · Steve"), "{shown}");
    assert!(shown.contains("**2.** <@9> · Alex"), "{shown}");
    let control = format!("cfg:{PANEL}:joining:remove:8");
    let actions = core.handle(
        member_press(&control, &[], &[OFFICER_ROLE], false, "b1"),
        now,
    );
    let shown = text(panel_of(&actions));
    assert!(shown.contains("**1.** <@9> · Alex"), "{shown}");
    assert_eq!(
        actions[1..],
        [
            saved(&[9], Some(sign_up_ref())),
            edited(ONE, "**1** player is waiting."),
            audited(titled(
                "Waitlist",
                "<@7> removed <@8> from the waitlist.",
                YELLOW,
                &[]
            )),
        ]
    );
}

#[test]
fn the_waitlist_section_shows_the_count_without_bold() {
    for (queue, waiting) in [
        (vec![9], "### Waitlist\n1 player is waiting."),
        (vec![8, 9], "### Waitlist\n2 players are waiting."),
    ] {
        let (settings, kept) = open_waitlist();
        let waitlist = state(&queue, Some(sign_up_ref()));
        let (mut core, now) = connected_core_with((settings, Kept { waitlist, ..kept }));
        let open = member_press("open:joining", &[], &[OFFICER_ROLE], false, "t1");
        let shown = text(panel_of(&core.handle(open, now)));
        assert!(shown.contains(waiting), "{shown}");
    }
}

#[test]
fn the_sign_up_message_shows_the_queue_as_a_bar() {
    let cases = [
        (vec![], ONE, "**1** player is waiting."),
        (vec![9], TWO, "**2** players are waiting."),
        (
            (10..20).collect(),
            "🟩🟩🟩🟩🟩🟩🟩🟩🟩🟩",
            "**11** players are waiting.",
        ),
    ];
    for (queue, bar, waiting) in cases {
        let (mut core, now) = connected_core_with({
            let (settings, kept) = open_waitlist();
            (
                settings,
                Kept {
                    waitlist: state(&queue, Some(sign_up_ref())),
                    ..kept
                },
            )
        });
        let actions = core.handle(press("waitlist:join", 8), now);
        assert!(actions.contains(&edited(bar, waiting)), "{actions:?}");
    }
}

// Steve (8) is banned, so a slot would only go to waste.
#[test]
fn a_banned_player_cannot_join_the_queue() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = open_waitlist();
        let bans = vec![super::bans::ban("griefing", None)];
        (settings, Kept { bans, ..kept })
    });
    assert_eq!(
        core.handle(press("waitlist:join", 8), now),
        [refused(
            "You are banned from the guild, so you can't join the waitlist."
        )]
    );
}

#[test]
fn a_ban_takes_the_player_off_the_queue() {
    let (mut core, now) = ready_core_with({
        let (settings, kept) = open_waitlist();
        let waitlist = state(&[8, 9], Some(sign_up_ref()));
        (settings, Kept { waitlist, ..kept })
    });
    let admin = &[ADMIN_ROLE];
    let banned = core.handle(
        super::rank_limits::slash_as("ban", &["Steve", "griefing"], admin),
        now,
    );
    for expected in [
        saved(&[9], Some(sign_up_ref())),
        edited(ONE, "**1** player is waiting."),
    ] {
        assert!(banned.contains(&expected), "{banned:?}");
    }
}
