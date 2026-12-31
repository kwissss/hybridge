use std::time::Instant;

use super::link_message::LinkMessage;
use super::setting::{KEYS, Settings};
use super::waitlist::Waitlist;
use super::{Action, AlertKind, Core, RankRule};

// What a feature does when it can start. Starts run in this order, each once.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Start {
    StatusCard,
    SignUp,
    LinkMessage,
    ForgetWebhookRefusals,
    ForgetNicknameRefusals,
    Resync,
    CheckSlots,
    RunRanksAgain,
}

// What each feature had before a change, so that the features that it lets run can start.
pub(super) struct Able {
    settings: Settings,
    rules: Vec<RankRule>,
    met: Vec<bool>,
}

impl Core {
    pub(super) fn able(&self) -> Able {
        Able {
            settings: self.settings.clone(),
            rules: self.auto_ranks.rules.clone(),
            met: self.rows().iter().map(|row| self.met(&row.need)).collect(),
        }
    }

    // A feature starts once it has what it needs, and again when a setting or the rank rules
    // that it runs with change. A granted permission, a new setting, new rules, and a game
    // permission tried again are the same change.
    pub(super) fn start_able(&mut self, before: Able, now: Instant) -> Vec<Action> {
        let mut starts: Vec<Start> = self
            .rows()
            .into_iter()
            .zip(before.met)
            .filter(|(row, met)| {
                (!met && self.met(&row.need))
                    || (row.rules && before.rules != self.auto_ranks.rules)
                    || KEYS.into_iter().any(|key| {
                        (row.keys)(key) && before.settings.get(key) != self.settings.get(key)
                    })
            })
            .flat_map(|(row, _)| row.starts.iter().copied())
            .collect();
        starts.sort();
        starts.dedup();
        starts
            .into_iter()
            .flat_map(|start| self.start(start, &before.settings, now))
            .collect()
    }

    fn start(&mut self, start: Start, before: &Settings, now: Instant) -> Vec<Action> {
        match start {
            Start::StatusCard if self.settings.log_channel().is_some() => {
                vec![Action::alert(AlertKind::BridgeStatus, self.status_card())]
            }
            Start::SignUp if self.waitlist_sign_up() != self.settings.waitlist_channel() => {
                let actions = self.move_standing::<Waitlist>(now);
                self.read_slots(now);
                actions
            }
            Start::LinkMessage => self.start_standing::<LinkMessage>(now),
            Start::ForgetWebhookRefusals => {
                let bridge = [
                    self.settings.guild_channel(),
                    self.settings.officer_channel(),
                ];
                for channel in bridge.into_iter().flatten() {
                    self.forget_webhook_refusal(channel);
                }
                vec![]
            }
            // Without Manage Nicknames, Discord refused every rename, so the refusals say
            // nothing.
            Start::ForgetNicknameRefusals => {
                self.forget_nickname_refusals();
                vec![]
            }
            Start::Resync => self.resync(before),
            Start::CheckSlots => {
                self.check_slots(now);
                vec![]
            }
            Start::RunRanksAgain => {
                self.run_ranks_again();
                vec![]
            }
            Start::StatusCard | Start::SignUp => vec![],
        }
    }
}
