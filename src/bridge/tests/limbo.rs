use super::*;

struct Account {
    core: Core,
    start: Instant,
}

impl Account {
    fn logged_in() -> Self {
        let mut account = Account {
            core: core_from(settings()),
            start: Instant::now(),
        };
        account.handle(0, Event::Connected(Side::Minecraft));
        account.handle(0, english_header());
        account
    }

    // Whether the event sends a `limbo`.
    fn handle(&mut self, second: u64, event: Event) -> bool {
        let now = self.start + Duration::from_secs(second);
        sends(self.core.handle(event, now)).contains(&limbo())
    }

    // The seconds at which a `limbo` goes out, with a tick each second.
    fn limbos(&mut self, from: u64, to: u64) -> Vec<u64> {
        (from..=to)
            .filter(|&second| self.handle(second, Event::Tick))
            .collect()
    }
}

#[test]
fn an_account_that_hypixel_moves_out_of_limbo_goes_back_once() {
    let mut account = Account::logged_in();
    assert!(!account.handle(5, Event::InLimbo(true)));
    assert!(account.limbos(6, 99).is_empty());
    assert!(account.handle(100, Event::InLimbo(false)));
    assert!(!account.handle(101, Event::InLimbo(true)));
    assert!(account.limbos(102, 1000).is_empty());
}

#[test]
fn a_refused_limbo_goes_again_after_a_growing_pause() {
    let mut account = Account::logged_in();
    assert!(account.handle(5, Event::InLimbo(false)));
    // Hypixel moves the account from one lobby to another.
    assert!(!account.handle(6, Event::InLimbo(false)));
    assert_eq!(
        account.limbos(7, 1300),
        [15, 35, 75, 155, 315, 615, 915, 1215]
    );
    assert!(!account.handle(1301, Event::InLimbo(true)));
    assert!(account.limbos(1302, 2000).is_empty());
    assert!(account.handle(2001, Event::InLimbo(false)));
    assert_eq!(account.limbos(2002, 2040), [2011, 2031]);
}

#[test]
fn an_account_that_hypixel_moves_out_after_each_arrival_waits_a_growing_pause() {
    let mut account = Account::logged_in();
    let mut limbos = Vec::new();
    for second in 5..=1300 {
        if account.handle(second, Event::InLimbo(false)) {
            limbos.push(second);
        }
        assert!(!account.handle(second, Event::InLimbo(true)));
    }
    assert_eq!(limbos, [5, 15, 35, 75, 155, 315, 615, 915, 1215]);
}

#[test]
fn five_minutes_in_limbo_end_the_growing_pause() {
    for (out, limbos) in [(399, vec![439, 519]), (400, vec![410, 430, 470])] {
        let mut account = Account::logged_in();
        assert!(account.handle(70, Event::InLimbo(false)));
        assert_eq!(account.limbos(71, 99), [80]);
        assert!(!account.handle(100, Event::InLimbo(true)));
        // Hypixel moves the account from one Limbo to another.
        assert!(!account.handle(200, Event::InLimbo(true)));
        assert!(account.limbos(201, out - 1).is_empty());
        assert!(account.handle(out, Event::InLimbo(false)), "{out}");
        assert_eq!(account.limbos(out + 1, out + 130), limbos, "{out}");
    }
}

// The line after another one waits half a second.
#[test]
fn a_waiting_limbo_does_not_go_out_once_the_account_is_in_limbo() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    logs_in(&mut core, at(0));
    assert_eq!(sends(core.handle(Event::InLimbo(false), at(100))), []);
    core.handle(Event::InLimbo(true), at(200));
    let members = Action::SendInGame("g members".into());
    assert_eq!(sends(core.handle(Event::Tick, at(500))), [members]);
}

#[test]
fn a_login_sends_one_limbo_while_another_waits() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    logs_in(&mut core, at(0));
    assert_eq!(sends(core.handle(Event::InLimbo(false), at(100))), []);
    core.handle(Event::Disconnected(Side::Minecraft), at(200));
    logs_in(&mut core, at(300));
    let sent = (500..=5000)
        .step_by(500)
        .flat_map(|ms| sends(core.handle(Event::Tick, at(ms))));
    assert_eq!(sent.filter(|sent| *sent == limbo()).count(), 1);
}

#[test]
fn a_disconnect_ends_the_tries_and_a_login_sends_one_limbo() {
    let mut account = Account::logged_in();
    assert!(account.handle(5, Event::InLimbo(false)));
    account.handle(6, Event::Disconnected(Side::Minecraft));
    assert!(account.limbos(7, 99).is_empty());
    account.handle(100, Event::Connected(Side::Minecraft));
    assert!(account.handle(100, english_header()));
    assert!(account.limbos(101, 200).is_empty());
    assert!(account.handle(201, Event::InLimbo(false)));
    assert_eq!(account.limbos(202, 240), [211, 231]);
}
