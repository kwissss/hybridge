use super::auto_rank_runs::on;
use super::auto_ranks::rule;
use super::invitations::INVITATION;
use super::moderation::{audit, audit_at, officer_slash, press, slash_interaction};
use super::unhandled_lines::LOGIN_MOTD;
use super::*;

const NOT_KNOWN: &str =
    "Hybridge doesn't know yet if the bridge account is in a guild. Try again in a minute.";

const DAY: Duration = Duration::from_secs(86_400);

fn press_interaction() -> Interaction {
    Interaction {
        id: NonZeroU64::new(700).unwrap(),
        token: "b1".into(),
    }
}

fn refused(interaction: Interaction, title: &str, audit: Action) -> Vec<Action> {
    vec![
        Action::Respond {
            interaction,
            response: Response::PrivateCard(answer(title, NOT_KNOWN, RED)),
        },
        audit,
    ]
}

fn and_later_sends(core: &mut Core, mut actions: Vec<Action>, now: Instant) -> Vec<Action> {
    actions.extend(sends_over_time(core, Vec::new(), now));
    actions
}

fn admin_press(button: &str) -> Event {
    Event::Press(Press {
        interaction: press_interaction(),
        kind: PressKind::Control,
        control: button.into(),
        values: Vec::new(),
        bots: Vec::new(),
        user: NonZeroU64::new(7).unwrap(),
        name: "Alice".into(),
        avatar: String::new(),
        roles: vec![NonZeroU64::new(ADMIN_ROLE).unwrap()],
        manager: false,
        server: Some(SERVER),
    })
}

// What each feature does right after a login, before the member list shows Hypixel's answer.
// Hypixel reads /guild accept as a join request inside a guild and as an invitation outside
// one, so no accept runs while the bridge cannot tell which.
#[test]
fn each_feature_has_a_rule_for_a_standing_that_is_not_known_yet() {
    type Observed = fn() -> Vec<Action>;
    let rows: [(&str, Observed, Vec<Action>); 7] = [
        (
            "/accept",
            || {
                let (mut core, now) = ready_core();
                let actions = core.handle(officer_slash("accept", &["Steve"], "t1"), now);
                and_later_sends(&mut core, actions, now)
            },
            refused(
                slash_interaction("t1"),
                "Accept",
                audit("Accept", "/accept Steve", NOT_KNOWN, RED),
            ),
        ),
        (
            "the join request's Accept",
            || {
                let (mut core, now) = ready_core();
                let actions = core.handle(press("join-accept:Steve", "b1"), now);
                and_later_sends(&mut core, actions, now)
            },
            refused(
                press_interaction(),
                "Accept",
                audit("Accept", "/accept Steve", NOT_KNOWN, RED),
            ),
        ),
        (
            "the invitation's Accept",
            || {
                let (mut core, now) = ready_core();
                let actions =
                    core.handle(admin_press("invitation-accept:Steve:Steve:MyGuild"), now);
                and_later_sends(&mut core, actions, now)
            },
            refused(
                press_interaction(),
                "Accept invitation",
                audit_at("Accept invitation", "/g accept Steve", NOT_KNOWN, RED, 2),
            ),
        ),
        // An account that was never in a guild takes its first invitation, for the setup.
        (
            "an invitation that arrives",
            || {
                let (mut core, now) = ready_core();
                let actions = core.handle(line(INVITATION), now);
                sends_over_time(&mut core, actions, now)
            },
            vec![Action::SendInGame("g accept Steve".into())],
        ),
        // The member list of the login is on its way.
        (
            "the member list",
            || {
                let (mut core, now) = ready_core();
                let actions = core.handle(slash("list", 9, "t0"), now);
                sends_over_time(&mut core, actions, now)
            },
            vec![],
        ),
        (
            "the daily rank run",
            || {
                let rules = vec![
                    rule("Member", None, None, None),
                    rule("Elite", Some(50_000), None, None),
                ];
                let (mut core, now) = ready_core_with(on(rules));
                core.handle(Event::Tick, now + DAY)
                    .into_iter()
                    .filter(|action| matches!(action, Action::Save(Part::LastRankRun(_))))
                    .collect()
            },
            vec![],
        ),
        (
            "relayed chat",
            || {
                let (mut core, now) = ready_core();
                core.handle(discord("Alice", "hello there"), now)
            },
            vec![gc("Alice: hello there")],
        ),
    ];
    let failed: Vec<String> = rows
        .into_iter()
        .filter_map(|(label, observed, expected)| {
            let got = observed();
            (got != expected).then(|| format!("{label}: {got:?}"))
        })
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
}

// captured: Hypixel's greeting when the account arrives in Limbo.
pub(super) const LIMBO_GREETING: [&str; 2] =
    ["You were spawned in Limbo.", "/limbo for more information."];

// The member list of a made-up guild in which the account Bridgey is the Guild Master.
fn bridgey_listed() -> Vec<Event> {
    [
        "-----------------------------------------------------",
        "Guild Name: Made Up Guild",
        "",
        "                             -- Guild Master --",
        "[MVP+] Bridgey ●  ",
        "",
        "Total Members: 1",
        "Online Members: 1",
        "Offline Members: 0",
        "-----------------------------------------------------",
    ]
    .into_iter()
    .map(line)
    .collect()
}

// Live after a restart: the run before had said the online line two minutes earlier, so
// Hypixel refused it as a repeat, more than a second after it went out. The member list waits
// for that answer.
#[test]
fn the_member_list_puts_the_account_in_a_guild_and_the_permissions_and_guild_info_are_read_right_after()
 {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut sent = sends(core.handle(Event::Connected(Side::Minecraft), start));
    core.handle(account_login("Bridgey"), start);
    for text in LIMBO_GREETING {
        core.handle(line(text), start);
    }
    for (event, ms) in [
        (Event::Tick, 1000),
        (Event::Tick, 2000),
        (line("You cannot say the same message twice!"), 2500),
    ] {
        sent.extend(sends(core.handle(event, at(ms))));
    }
    assert_eq!(
        sent,
        [
            limbo(),
            online_line(),
            Action::SendInGame("g members".into())
        ]
    );
    let now = start + Duration::from_secs(3);
    let mut actions = Vec::new();
    for event in bridgey_listed() {
        actions.extend(core.handle(event, now));
    }
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            Action::SendInGame("g mypermissions".into()),
            Action::SendInGame("g info".into())
        ]
    );
}

// The guild's MOTD at login can come while the member list waits for its answer.
#[test]
fn the_motd_at_login_is_not_the_member_list() {
    let mut core = core_from(settings());
    let start = Instant::now();
    core.handle(Event::Connected(Side::Minecraft), start);
    core.handle(account_login("Bridgey"), start);
    core.handle(Event::Tick, start + Duration::from_secs(1));
    core.handle(
        line("You cannot say the same message twice!"),
        start + Duration::from_secs(1),
    );
    core.handle(Event::Tick, start + Duration::from_secs(2));
    let now = start + Duration::from_secs(3);
    let mut actions = Vec::new();
    for text in LOGIN_MOTD {
        actions.extend(core.handle(line(text), now));
    }
    for event in bridgey_listed() {
        actions.extend(core.handle(event, now));
    }
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            Action::SendInGame("g mypermissions".into()),
            Action::SendInGame("g info".into())
        ]
    );
}
