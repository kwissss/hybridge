use super::auto_rank_runs::on;
use super::auto_ranks::rule;
use super::invitations::INVITATION;
use super::moderation::{audit, audit_at, officer_slash, press, slash_interaction};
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
    Event::ButtonPress(ButtonPress {
        interaction: press_interaction(),
        button: button.into(),
        user: NonZeroU64::new(7).unwrap(),
        author: user("Alice"),
        roles: vec![NonZeroU64::new(ADMIN_ROLE).unwrap()],
        manager: false,
        server: Some(SERVER),
    })
}

// What each feature does right after a login, before the online line shows Hypixel's answer.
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
            vec![Action::SendInGame("g accept Steve".into()), online_line()],
        ),
        (
            "the member list",
            || {
                let (mut core, now) = ready_core();
                let actions = core.handle(slash("list", 9, "t0"), now);
                sends_over_time(&mut core, actions, now)
            },
            vec![Action::SendInGame("g members".into())],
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
