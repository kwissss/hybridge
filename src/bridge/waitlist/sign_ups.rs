use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::{Change, Eligibility};
use crate::bridge::cards::{GREEN, RED};
use crate::bridge::lookups::{Asking, Profile, Question};
use crate::bridge::requester::{CommandAnswer, Requester};
use crate::bridge::{Action, Card, Core, PlayerUuid, Press};

// Each press on Join can send a request, so all of them wait this long after a failed one.
const FAILED_PAUSE: Duration = Duration::from_secs(60);
const ONCE_REACHED: &str = "Press Join again once you reach it.";
const NOT_CHECKED: &str = "Hybridge couldn't check your SkyBlock level. Try again in a minute.";
pub(super) const LEFT_FIRST: &str = "You pressed Leave, so you didn't join the waitlist.";

#[derive(Default)]
pub(in crate::bridge) struct LevelChecks {
    // The presses on Join that wait for the player's level. A press is None once its member
    // pressed Leave. It still takes the answer, because a failed one pauses the checks.
    pub(in crate::bridge) asking: Asking<Option<SignUp>>,
    failed_at: Option<Instant>,
}

pub(in crate::bridge) struct SignUp {
    member: NonZeroU64,
    requester: Requester,
}

impl Core {
    pub(super) fn join_pressed(&mut self, press: Press, now: Instant) -> Vec<Action> {
        let sign_up = SignUp {
            member: press.user,
            requester: Requester::press(press.interaction),
        };
        let uuid = match self.may_sign_up(sign_up.member) {
            Ok(uuid) => uuid,
            Err((text, color)) => return self.sign_up_answer(sign_up.requester, &text, color, now),
        };
        if self.settings.min_level() == 0 || !self.settings.lookups() {
            return self.join_queue(sign_up, now);
        }
        let checks = &mut self.waitlist.level_checks;
        if (checks.failed_at).is_some_and(|at| now.duration_since(at) < FAILED_PAUSE) {
            return self.sign_up_answer(sign_up.requester, NOT_CHECKED, RED, now);
        }
        let (wait, requester) = sign_up.requester.waits(true);
        checks.asking.push(
            uuid,
            Some(SignUp {
                requester,
                ..sign_up
            }),
        );
        let mut actions: Vec<Action> = wait.into_iter().collect();
        actions.extend(self.ask_hypixel(Question::Profile(uuid), now));
        actions
    }

    // Each press on Join that still waits for the member's level gets its final answer.
    pub(super) fn withdraw_sign_ups(&mut self, member: NonZeroU64, now: Instant) -> Vec<Action> {
        let asking = &mut self.waitlist.level_checks.asking;
        let withdrawn: Vec<SignUp> = (asking.entries())
            .filter_map(|entry| entry.take_if(|sign_up| sign_up.member == member))
            .collect();
        (withdrawn.into_iter())
            .flat_map(|sign_up| self.sign_up_answer(sign_up.requester, LEFT_FIRST, GREEN, now))
            .collect()
    }

    // The queue, the link, the bans, and the settings can change while the bridge waits for the
    // level, so each check runs again.
    pub(in crate::bridge) fn sign_up_level_found(
        &mut self,
        sign_up: Option<SignUp>,
        asked: PlayerUuid,
        profile: &Result<Option<Profile>, String>,
        now: Instant,
    ) -> Vec<Action> {
        self.waitlist.level_checks.failed_at = profile.is_err().then_some(now);
        let Some(sign_up) = sign_up else {
            return vec![];
        };
        let min = self.settings.min_level();
        let refused = match (self.may_sign_up(sign_up.member), profile) {
            (Err(refused), _) => Some(refused),
            (Ok(_), _) if min == 0 => None,
            (Ok(uuid), _) if uuid != asked => Some((NOT_CHECKED.into(), RED)),
            (Ok(_), Err(_)) => Some((NOT_CHECKED.into(), RED)),
            (Ok(_), Ok(None)) => Some((
                format!(
                    "You have no SkyBlock profile, and the guild asks for level {min}. {ONCE_REACHED}"
                ),
                RED,
            )),
            (Ok(_), Ok(Some(found))) if found.best_level < u64::from(min) => Some((
                format!(
                    "You're level {}, and the guild asks for {min}. {ONCE_REACHED}",
                    found.best_level
                ),
                RED,
            )),
            (Ok(_), Ok(Some(_))) => None,
        };
        match refused {
            Some((text, color)) => self.sign_up_answer(sign_up.requester, &text, color, now),
            None => self.join_queue(sign_up, now),
        }
    }

    // The player whose level counts, or the answer with its color when the member cannot join
    // the queue.
    fn may_sign_up(&self, member: NonZeroU64) -> Result<PlayerUuid, (String, u32)> {
        if !self.waitlist_open() {
            return Err(("The waitlist is closed.".into(), RED));
        }
        if self.waitlist.offer_index(member).is_some() {
            let text = "You have an offer already. Check your DMs.";
            return Err((text.into(), GREEN));
        }
        if let Some(index) = self.waitlist.queue_index(member) {
            let text = format!("You are number {} on the waitlist.", index + 1);
            return Err((text, GREEN));
        }
        let refused = match self.eligibility(member) {
            Eligibility::Eligible(uuid) | Eligibility::NotKnownYet(uuid) => return Ok(uuid),
            Eligibility::NoLink => {
                "You need a linked Minecraft account to join the waitlist. Run /link first."
            }
            Eligibility::InGuild => "You are already in the guild.",
            Eligibility::Banned => "You are banned from the guild, so you can't join the waitlist.",
        };
        Err((refused.into(), RED))
    }

    fn join_queue(&mut self, sign_up: SignUp, now: Instant) -> Vec<Action> {
        self.waitlist.queue.push(sign_up.member);
        let text = format!(
            "You're number {} on the waitlist. You get a DM when a slot is yours.",
            self.waitlist.queue.len()
        );
        let mut actions = self.sign_up_answer(sign_up.requester, &text, GREEN, now);
        actions.extend(self.follow_up(vec![Change::JoinedQueue], now));
        actions
    }

    fn sign_up_answer(
        &mut self,
        requester: Requester,
        text: &str,
        color: u32,
        now: Instant,
    ) -> Vec<Action> {
        let card = Card::titled("Waitlist", text, color);
        self.answer(requester, CommandAnswer::on_discord(card).private(), now)
    }
}
