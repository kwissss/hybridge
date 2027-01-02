use std::time::{Duration, Instant};

use super::commands::replies;
use super::guild_reads::{Answer, GuildRead};
use super::missed_logins::MissedLogins;
use super::send_queue::LineId;
use super::{Action, Core, PlayerUuid};

// Turns the guild join and leave notifications of the bridge account on when they are off, and off
// when they are on. Nothing shows their state without a change.
const SWITCH: &str = "g notifications";
const ON: &str = "Enabled guild join/leave notifications!";
const ANSWERS: [&str; 3] = [
    ON,
    "Disabled guild join/leave notifications!",
    "Please wait before doing that again!",
];

// Hypixel refuses the command when it comes again too soon.
const PAUSE: Duration = Duration::from_secs(5);
const MOST_COMMANDS: u32 = 10;
const RUN_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

// The runs that turn the notifications on, once the missed logins tell that they are off.
#[derive(Default)]
pub(super) struct NotificationsSwitch {
    account: Option<PlayerUuid>,
    started: Option<Instant>,
    run: Option<Run>,
}

struct Run {
    commands: u32,
    next: Instant,
    // The command that has no outcome yet.
    line: Option<LineId>,
}

struct Switch;

impl GuildRead for Switch {
    fn kind(&self) -> &'static str {
        SWITCH
    }

    fn one_line(&self, text: &str) -> bool {
        ANSWERS.contains(&text) || replies::rejects(text)
    }

    fn answered(
        self: Box<Self>,
        core: &mut Core,
        answer: Option<Answer>,
        now: Instant,
    ) -> Vec<Action> {
        let on = answer.is_some_and(|answer| answer.lines().contains(&ON));
        core.notifications_switched(on, now);
        vec![]
    }

    // A command that waited too long must not go out after the next one.
    fn asked(&self) -> bool {
        true
    }

    fn goes_again(&self) -> bool {
        false
    }

    fn failed(self: Box<Self>, core: &mut Core, _: &str, now: Instant) -> Vec<Action> {
        core.notifications_switched(false, now);
        vec![]
    }
}

impl Core {
    // The count of the missed logins and the limit of the runs belong to one bridge account.
    pub(super) fn notifications_of(&mut self, account: PlayerUuid) {
        if self.notifications_switch.account == Some(account) {
            return;
        }
        self.drop_notifications_command();
        self.missed_logins = MissedLogins::default();
        self.notifications_switch = NotificationsSwitch {
            account: Some(account),
            ..NotificationsSwitch::default()
        };
    }

    // The run goes on after the next full member list. An entry that stays would take the answer of
    // that list.
    pub(super) fn drop_notifications_command(&mut self) {
        let run = self.notifications_switch.run.as_mut();
        if let Some(line) = run.and_then(|run| run.line.take()) {
            self.runner.take(line);
            self.send_queue.remove(line);
        }
    }

    fn notifications_switched(&mut self, on: bool, now: Instant) {
        if on {
            self.end_notifications_run();
        } else if let Some(run) = &mut self.notifications_switch.run {
            run.line = None;
            run.next = now + PAUSE;
        }
    }

    fn end_notifications_run(&mut self) {
        self.notifications_switch.run = None;
        self.missed_logins.start_over();
    }

    pub(super) fn notifications_tick(&mut self, now: Instant) -> Option<Action> {
        if self.last_seen.in_gap() {
            return None;
        }
        let switch = &mut self.notifications_switch;
        let may_start = (switch.started).is_none_or(|started| now >= started + RUN_EVERY);
        if switch.run.is_none() && may_start && self.missed_logins.enough() {
            switch.started = Some(now);
            switch.run = Some(Run {
                commands: 0,
                next: now,
                line: None,
            });
        }
        let run = (switch.run.as_mut()).filter(|run| run.line.is_none() && now >= run.next)?;
        if run.commands == MOST_COMMANDS {
            self.end_notifications_run();
            return Some(Action::LogNotificationsOff);
        }
        run.commands += 1;
        let line = self.read_in_game(Switch);
        if let Some(run) = &mut self.notifications_switch.run {
            run.line = Some(line);
        }
        None
    }
}
