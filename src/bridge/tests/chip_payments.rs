use super::chips::{MEMBERS, account, chips_core, on, saves, steve};
use super::fun::{alex_types, steve_types};
use super::interaction_answers::slash_with;
use super::mentions::mentions;
use super::next_ranks::answer_card;
use super::panel::{open, panel_press};
use super::player_links::{directory_knows, link, mojang};
use super::*;

#[test]
fn a_payment_moves_chips_between_two_players_in_one_save() {
    // Dave is outside the guild.
    for to in ["Alex", "Dave"] {
        let (answer, saved) = steve(vec![], &[], &format!("!pay {to} 200"));
        let line = format!("Steve paid 200 chips to {to}, and now has 300.");
        assert_eq!(answer, line);
        assert_eq!(saved, [[account("Steve", 300), account(to, 700)]]);
    }
    let (answer, saved) = steve(vec![], &[], "!pay Steve 200");
    assert_eq!(answer, "You can't pay yourself.");
    assert!(saved.is_empty(), "{saved:?}");
}

// Alice writes the message as member 9, and member 8 has no link.
#[test]
fn a_mention_names_the_player_who_gets_the_chips_and_never_the_payer() {
    for (typed, saved, line) in [
        (
            "!pay <@7> 200",
            vec![vec![account("Alex", 300), account("Steve", 700)]],
            "Alex paid 200 chips to Steve, and now has 300.",
        ),
        ("!pay <@9> 200", vec![], "You can't pay yourself."),
        (
            "!pay <@8> 200",
            vec![],
            "Zed has no linked Minecraft account. Type their Minecraft name instead.",
        ),
        ("!bal <@7>", vec![], "Steve has 500 chips."),
    ] {
        let kept = Kept {
            player_names: directory_knows(&["Steve", "Alex"]),
            links: vec![link(7, "Steve"), link(9, "Alex")],
            ..Kept::default()
        };
        let (mut core, now) = settled_core_with((on(), kept));
        let names = [(7, "Yan"), (8, "Zed"), (9, "Alice")];
        let actions = core.handle(mentions(typed, &names), now);
        assert_eq!(saves(&actions), saved, "{typed}");
        let sent = sends(shown_over_time(&mut core, actions, now));
        assert!(sent.contains(&gc(line)), "{typed}: {sent:?}");
    }
}

#[test]
fn nobody_can_pay_the_bridge_account() {
    let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[]);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let actions = core.handle(steve_types("!pay TIDEWATERRRRRRRR 200"), now);
    assert!(saves(&actions).is_empty(), "{actions:?}");
    let sent = sends_over_time(&mut core, actions, now);
    let refusal = gc("You can't pay the bridge account.");
    assert!(sent.contains(&refusal), "{sent:?}");
}

#[test]
fn a_corrected_name_works_three_seconds_after_the_wrong_one() {
    for (wrong, right, line) in [
        (
            "!pay Alxe 200",
            "!pay Alex 200",
            "Steve paid 200 chips to Alex, and now has 300.",
        ),
        ("!bal Alxe", "!bal Alex", "Alex has 500 chips."),
    ] {
        let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[]);
        let mut asked = core.handle(steve_types(wrong), now);
        asked.extend(core.handle(no_player("alxe"), now));
        assert!(saves(&asked).is_empty(), "{asked:?}");
        let unknown = gc("No player is named Alxe.");
        assert!(asked.contains(&unknown), "{asked:?}");
        core.handle(echo("No player is named Alxe."), now);
        let later = now + Duration::from_secs(3);
        let actions = core.handle(steve_types(right), later);
        let sent = sends_over_time(&mut core, actions, later);
        assert!(sent.contains(&gc(line)), "{sent:?}");
    }
}

// Mojang's answer for a name can come after the payer spent the chips.
#[test]
fn a_payment_that_waits_for_a_name_cannot_spend_chips_twice() {
    let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[(2, 1)]);
    let asked = core.handle(steve_types("!pay Zoe 500"), now);
    assert!(saves(&asked).is_empty(), "{asked:?}");
    let lost = core.handle(steve_types("!bet flip 500"), now);
    assert_eq!(saves(&lost), [[account("Steve", 0)]]);
    let found = core.handle(mojang("Zoe"), now);
    assert!(saves(&found).is_empty(), "{found:?}");
    let sent = sends_over_time(&mut core, found, now);
    let refusal = gc("Steve, you only have 0 chips. Get more with !daily.");
    assert!(sent.contains(&refusal), "{sent:?}");
}

#[test]
fn a_late_refusal_on_discord_names_the_slash_command() {
    let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[(2, 1)]);
    core.handle(slash_with(OTHER_CHANNEL, "pay", &["Zoe", "500"]), now);
    core.handle(steve_types("!bet flip 500"), now);
    let found = core.handle(mojang("Zoe"), now);
    assert!(saves(&found).is_empty(), "{found:?}");
    let refusal = "**Steve**, you only have 0 chips. Get more with /daily.";
    let card = Card::new(RED, None, vec![refusal.into()], vec![]);
    assert_eq!(answer_card(found), card);
}

// Mojang can take a minute to answer, and the game shows nothing until then.
#[test]
fn a_payer_whose_payment_waits_for_a_name_cannot_pay_again() {
    for again in ["!pay Zoe 200", "!pay zoe 100", "!pay Alex 200"] {
        let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[]);
        let after = |seconds: u64| now + Duration::from_secs(seconds);
        core.handle(steve_types("!pay Zoe 200"), now);
        let refused = core.handle(steve_types(again), after(4));
        assert!(saves(&refused).is_empty(), "{again}: {refused:?}");
        let sent = sends_over_time(&mut core, refused, after(4));
        let line = "Steve, your last payment is still on its way. Try again in a minute.";
        assert!(sent.contains(&gc(line)), "{again}: {sent:?}");
        let found = core.handle(mojang("Zoe"), after(10));
        let paid = [account("Steve", 300), account("Zoe", 700)];
        assert_eq!(saves(&found), [paid], "{again}");
        let next = core.handle(steve_types("!pay Zoe 100"), after(20));
        let paid = [account("Steve", 200), account("Zoe", 800)];
        assert_eq!(saves(&next), [paid], "{again}");
    }
}

#[test]
fn payments_of_two_players_can_wait_for_one_name() {
    let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[]);
    core.handle(steve_types("!pay Zoe 200"), now);
    let later = now + Duration::from_secs(4);
    core.handle(alex_types("!pay Zoe 100"), later);
    let found = core.handle(mojang("Zoe"), later);
    let paid = [
        [account("Steve", 300), account("Zoe", 700)],
        [account("Alex", 400), account("Zoe", 800)],
    ];
    assert_eq!(saves(&found), paid);
}

#[test]
fn a_payment_whose_name_was_not_found_holds_up_no_other() {
    for status in [404, 500] {
        let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[]);
        core.handle(steve_types("!pay Zoe 200"), now);
        let zoe = Fetch::UuidOfName("zoe".into());
        core.handle(fetched_with_limit(zoe, status, "", None), now);
        let next = core.handle(steve_types("!pay Alex 200"), now + Duration::from_secs(4));
        let paid = [account("Steve", 300), account("Alex", 700)];
        assert_eq!(saves(&next), [paid], "{status}");
    }
}

#[test]
fn a_payment_that_waits_for_a_name_stops_when_chips_turn_off() {
    for turned_off in [false, true] {
        let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[]);
        core.handle(steve_types("!pay Zoe 500"), now);
        if turned_off {
            open(&mut core, now);
            core.handle(panel_press("toggle:chips.enabled", &[], "b1"), now);
        }
        let found = core.handle(mojang("Zoe"), now);
        let (saved, line) = if turned_off {
            let line = "Chips are off. An admin can turn them on in /config.";
            (vec![], line)
        } else {
            let paid = vec![account("Steve", 0), account("Zoe", 1_000)];
            (vec![paid], "Steve paid 500 chips to Zoe, and now has 0.")
        };
        assert_eq!(saves(&found), saved, "{line}");
        let sent = sends_over_time(&mut core, found, now);
        assert!(sent.contains(&gc(line)), "{sent:?}");
    }
}

const NO_ACCOUNT: &str = "You can't pay anyone until the bridge account is logged in.";

fn pays(player: &str) -> Event {
    slash_with(OTHER_CHANNEL, "pay", &[player, "200"])
}

#[test]
fn nobody_can_pay_before_the_login_names_the_bridge_account() {
    let kept = Kept {
        player_names: directory_knows(&["Steve", "Alex"]),
        links: vec![link(7, "Steve")],
        ..Kept::default()
    };
    let mut core = core_from((on(), kept));
    let now = Instant::now();
    core.handle(Event::Connected(Side::Discord), now);
    let refused = core.handle(pays("Alex"), now);
    assert!(saves(&refused).is_empty(), "{refused:?}");
    assert_eq!(answer_card(refused), answer("Pay", NO_ACCOUNT, RED));
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let paid = core.handle(pays("Alex"), now + Duration::from_secs(3));
    let rows = [account("Steve", 300), account("Alex", 700)];
    assert_eq!(saves(&paid), [rows]);
}

#[test]
fn a_payment_that_waits_for_a_name_stops_when_the_bridge_account_logs_out() {
    use super::moderation::{press, submit};
    let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[]);
    core.handle(pays("Zoe"), now);
    core.handle(super::logout::admin_slash("logout", "t2"), now);
    core.handle(press("confirm:600", "b1"), now);
    let logged_out = core.handle(submit("TIDEWATERRRRRRRR"), now);
    assert_eq!(
        logged_out.last(),
        Some(&Action::Logout(Logout::Account)),
        "{logged_out:?}"
    );
    let found = core.handle(mojang("Zoe"), now);
    assert!(saves(&found).is_empty(), "{found:?}");
    assert_eq!(answer_card(found), answer("Pay", NO_ACCOUNT, RED));
}
