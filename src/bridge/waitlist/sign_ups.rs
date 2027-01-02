use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::{Change, Eligibility};
use crate::bridge::answer_style::thousands;
use crate::bridge::asking::Asking;
use crate::bridge::cards::{GREEN, RED, unix};
use crate::bridge::coleweight::{Reading, top};
use crate::bridge::guild_minimums::{Check, LevelAnswer, PlaceAnswer};
use crate::bridge::linked_sign_ups::{AfterLink, SignUpPlace, link_first};
use crate::bridge::lookups::PLAYER_TTL;
use crate::bridge::player_api::ActiveProfiles;
use crate::bridge::questions::{PlayerRead, Question};
use crate::bridge::requester::{CommandAnswer, Requester};
use crate::bridge::{Action, Card, Cause, Core, PlayerUuid, Press};

// Each press on Join can send a request, so all of them wait this long after a failed one.
const FAILED_PAUSE: Duration = Duration::from_secs(60);
const ONCE_REACHED: &str = "Press Join again once you reach it.";
const NOT_CHECKED: &str = "Hybridge couldn't check your SkyBlock level. Try again in a minute.";
const PLACE_NOT_CHECKED: &str = "Hybridge couldn't check your Coleweight. Try again in a minute.";
const NO_COLEWEIGHT: &str =
    "Hybridge couldn't check your Coleweight, because ninjune.dev has none for you.";
const HIDDEN_API: &str = "Your SkyBlock API is hidden, so Hybridge can't check your Coleweight. Turn on Skills and Collections in the SkyBlock Menu under Settings, API Settings, then press Join again in a minute.";
pub(in crate::bridge) const IN_GUILD: &str = "You are already in the guild.";
pub(super) const LEFT_FIRST: &str = "You pressed Leave, so you didn't join the waitlist.";

#[derive(Default)]
pub(in crate::bridge) struct LevelChecks {
    // The presses on Join that wait for the player's level. A press is None once its member
    // pressed Leave. It still takes the answer, because a failed one pauses the checks.
    pub(in crate::bridge) asking: Asking<Option<SignUp>>,
    // The presses that wait for the player's Coleweight place, after the level.
    asking_place: Asking<SignUp>,
    failed_at: Option<Instant>,
}

pub(in crate::bridge) struct SignUp {
    member: NonZeroU64,
    requester: Requester,
    // The sentence about the link that this sign-up came with, which starts its final answer.
    linked: Option<String>,
}

enum Refused {
    NoLink,
    // The answer with its color.
    Told(String, u32),
}

impl LevelChecks {
    pub(in crate::bridge) fn read_ended(&mut self, good: bool, now: Instant) {
        self.failed_at = (!good).then_some(now);
    }
}

impl Core {
    pub(super) fn join_pressed(&mut self, press: Press, now: Instant) -> Vec<Action> {
        let sign_up = SignUp {
            member: press.user,
            requester: Requester::press(press.interaction),
            linked: None,
        };
        self.start_sign_up(sign_up, now)
    }

    pub(in crate::bridge) fn join_waitlist_after_link(
        &mut self,
        member: NonZeroU64,
        linked: String,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        let sign_up = SignUp {
            member,
            requester,
            linked: Some(linked),
        };
        self.start_sign_up(sign_up, now)
    }

    fn start_sign_up(&mut self, sign_up: SignUp, now: Instant) -> Vec<Action> {
        let cause = Cause::Waitlist(sign_up.member);
        let uuid = match self.may_sign_up(sign_up.member) {
            Ok(uuid) => uuid,
            Err(refused) => return self.refuse_sign_up(sign_up, refused),
        };
        if self.settings.level_check() != Check::Runs {
            return self.check_place(sign_up, uuid, now);
        }
        let checks = &mut self.waitlist.level_checks;
        if (checks.failed_at).is_some_and(|at| now.duration_since(at) < FAILED_PAUSE) {
            return self.sign_up_answer(sign_up, NOT_CHECKED, RED);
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
        // An answer without a request would start the pause of all presses.
        actions.extend(self.ask_hypixel_despite_failure(Question::Profile(uuid), cause, now));
        actions
    }

    // Each press on Join that still waits for the member's level gets its final answer.
    pub(super) fn withdraw_sign_ups(&mut self, member: NonZeroU64) -> Vec<Action> {
        let asking = &mut self.waitlist.level_checks.asking;
        let mut withdrawn: Vec<SignUp> = (asking.entries())
            .filter_map(|entry| entry.take_if(|sign_up| sign_up.member == member))
            .collect();
        let asking = &mut self.waitlist.level_checks.asking_place;
        withdrawn.extend(asking.extract_if(|sign_up| sign_up.member == member));
        (withdrawn.into_iter())
            .flat_map(|sign_up| self.sign_up_answer(sign_up, LEFT_FIRST, GREEN))
            .collect()
    }

    // The queue, the link, the bans, and the settings can change while the bridge waits for the
    // level, so each check runs again.
    pub(in crate::bridge) fn sign_up_level_found(
        &mut self,
        sign_up: Option<SignUp>,
        asked: PlayerUuid,
        read: &PlayerRead<Option<ActiveProfiles>>,
        now: Instant,
    ) -> Vec<Action> {
        let Some(sign_up) = sign_up else {
            return vec![];
        };
        // Until then, a press on Join gets the kept answer.
        let next_read = read.as_ref().map_or(String::new(), |read| {
            format!(
                "Hybridge can read your profile again <t:{}:R>.",
                unix(self.wall_time(read.at + PLAYER_TTL))
            )
        });
        let level = (read.as_ref()).map(|read| read.found.as_ref().map(|found| found.best().level));
        let answer = self.settings.judge_level(level);
        let refused = match (self.may_sign_up(sign_up.member), answer) {
            (Err(refused), _) => Some(refused),
            (Ok(_), LevelAnswer::NoMinimum) => None,
            (Ok(uuid), _) if uuid != asked => Some(Refused::Told(NOT_CHECKED.into(), RED)),
            (Ok(_), LevelAnswer::Failed { .. }) => Some(Refused::Told(NOT_CHECKED.into(), RED)),
            (Ok(_), LevelAnswer::NoProfile { min }) => Some(Refused::Told(
                format!(
                    "You have no SkyBlock profile, and the guild asks for level {min}. {ONCE_REACHED} {next_read}"
                ),
                RED,
            )),
            (Ok(_), LevelAnswer::Below { level, min }) => Some(Refused::Told(
                format!(
                    "You're level {level}, and the guild asks for {min}. {ONCE_REACHED} {next_read}"
                ),
                RED,
            )),
            (Ok(_), LevelAnswer::Met { .. }) => None,
        };
        match refused {
            Some(refused) => self.refuse_sign_up(sign_up, refused),
            None => self.check_place(sign_up, asked, now),
        }
    }

    // After the level, so that the service lists nobody who is refused anyway.
    fn check_place(&mut self, sign_up: SignUp, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        if self.settings.place_check() != Check::Runs {
            return self.join_queue(sign_up, now);
        }
        let (wait, requester) = sign_up.requester.waits(true);
        self.waitlist.level_checks.asking_place.push(
            uuid,
            SignUp {
                requester,
                ..sign_up
            },
        );
        let mut actions: Vec<Action> = wait.into_iter().collect();
        actions.extend(self.ask_coleweight(uuid, now));
        actions
    }

    // Each check runs again, as after the level.
    pub(in crate::bridge) fn sign_up_place_found(
        &mut self,
        asked: PlayerUuid,
        reading: &Reading,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for sign_up in self.waitlist.level_checks.asking_place.collect(asked) {
            let refused = match self.may_sign_up(sign_up.member) {
                Err(refused) => Some(refused),
                Ok(uuid) if uuid != asked => Some(Refused::Told(PLACE_NOT_CHECKED.into(), RED)),
                Ok(_) => self
                    .place_refusal(reading)
                    .map(|text| Refused::Told(text, RED)),
            };
            actions.extend(match refused {
                Some(refused) => self.refuse_sign_up(sign_up, refused),
                None => self.join_queue(sign_up, now),
            });
        }
        actions
    }

    fn place_refusal(&self, reading: &Reading) -> Option<String> {
        match self.settings.judge_place(&reading.found()) {
            PlaceAnswer::NoMinimum | PlaceAnswer::Met { .. } => None,
            PlaceAnswer::NotMet { place, lowest } => Some(format!(
                "You're at Coleweight place {}, and the guild asks for {}. {ONCE_REACHED}",
                thousands(u64::from(place)),
                top(lowest)
            )),
            PlaceAnswer::HiddenApi { .. } => Some(HIDDEN_API.into()),
            PlaceAnswer::Failed { .. } if *reading == Reading::Refused => {
                Some(NO_COLEWEIGHT.into())
            }
            PlaceAnswer::Failed { .. } => Some(PLACE_NOT_CHECKED.into()),
        }
    }

    // The player whose level counts, or why the member cannot join the queue.
    fn may_sign_up(&self, member: NonZeroU64) -> Result<PlayerUuid, Refused> {
        if !self.waitlist_open() {
            return Err(Refused::Told("The waitlist is closed.".into(), RED));
        }
        if self.waitlist.offer_index(member).is_some() {
            let text = "You have an offer already. Check your DMs.";
            return Err(Refused::Told(text.into(), GREEN));
        }
        if let Some(index) = self.waitlist.queue_index(member) {
            let text = format!("You are number {} on the waitlist.", index + 1);
            return Err(Refused::Told(text, GREEN));
        }
        let refused = match self.eligibility(member) {
            Eligibility::Eligible(uuid) | Eligibility::NotKnownYet(uuid) => return Ok(uuid),
            Eligibility::NoLink => return Err(Refused::NoLink),
            Eligibility::InGuild => IN_GUILD,
            Eligibility::Banned => "You are banned from the guild, so you can't join the waitlist.",
        };
        Err(Refused::Told(refused.into(), RED))
    }

    fn join_queue(&mut self, sign_up: SignUp, now: Instant) -> Vec<Action> {
        self.waitlist.queue.push(sign_up.member);
        let text = format!(
            "You're number {} on the waitlist. You get a DM when a slot is yours.",
            self.waitlist.queue.len()
        );
        let mut actions = self.sign_up_answer(sign_up, &text, GREEN);
        actions.extend(self.follow_up(vec![Change::JoinedQueue], now));
        actions
    }

    fn refuse_sign_up(&mut self, sign_up: SignUp, refused: Refused) -> Vec<Action> {
        match refused {
            Refused::Told(text, color) => self.sign_up_answer(sign_up, &text, color),
            // Also when the link went away during the checks, so no sentence names it.
            Refused::NoLink => {
                let card = link_first(SignUpPlace::Waitlist);
                self.answer(sign_up.requester, CommandAnswer::on_discord(card).private())
            }
        }
    }

    fn sign_up_answer(&mut self, sign_up: SignUp, text: &str, color: u32) -> Vec<Action> {
        let SignUp {
            requester, linked, ..
        } = sign_up;
        let Some(linked) = linked else {
            let card = Card::titled("Waitlist", text, color);
            return self.answer(requester, CommandAnswer::on_discord(card).private());
        };
        let then = match color {
            RED => AfterLink::Refused(text.into()),
            _ => AfterLink::SignedUp(text.into()),
        };
        self.answer_linked_sign_up(&linked, then, requester)
    }
}
