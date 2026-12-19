use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::bans::BAN;
use super::guild::{DEMOTE, KICK};
use super::moderation::Waiting;
use super::{Definition, Level, audit_entry, failure_card, find};
use crate::bridge::audit_entries::moderation_entry;
use crate::bridge::cards::{RED, YELLOW, escaped, unix};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::officer_actions::{Lookup, OfficerAction, Reply, Work};
use crate::bridge::posts::Owner;
use crate::bridge::{
    Action, Button, ButtonPress, Card, Core, MessageRef, Part, PlayerUuid, Post, Response,
};

const APPROVAL_TIME: Duration = Duration::from_secs(24 * 3600);
const ENDED: &str = "Nobody approved it within 24 hours.";
const RESTARTED: &str = "This request ended, because the bridge restarted.";
const APPROVE: &str = "approve:";
const DENY: &str = "deny:";

// Whether the button approves or denies, and the ID of the request.
pub(in crate::bridge) fn approval_button(id: &str) -> Option<(bool, &str)> {
    id.strip_prefix(APPROVE)
        .map(|id| (true, id))
        .or_else(|| Some((false, id.strip_prefix(DENY)?)))
}

// Whether an action waits for a second officer before it runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Approval {
    // An admin's action, or approval is off for it.
    NotNeeded,
    Needed,
    // The officer or admin who approved it.
    By(NonZeroU64),
}

// An approval request as the store keeps it, so that the next start can end it.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingApproval {
    pub post: MessageRef,
    pub officer: NonZeroU64,
    // As the officer wrote it.
    pub command: String,
    // If the player directory knew the player's name at the request.
    pub player_uuid: Option<PlayerUuid>,
}

impl OfficerAction {
    pub(in crate::bridge) fn player_uuid(&self) -> Option<PlayerUuid> {
        match self.lookup {
            Lookup::Found(uuid) | Lookup::NotNeeded(Some(uuid)) => Some(uuid),
            _ => None,
        }
    }

    // The officer who asked hears it in a DM, because the reply to the command is long gone.
    fn tell_officer(&self, text: String) -> Action {
        Action::DirectMessage {
            member: self.officer.asker.id,
            card: Card::new(RED, self.player_uuid(), vec![text], Vec::new()),
        }
    }
}

impl Core {
    // Admins need no approval.
    pub(in crate::bridge) fn approval(&self, definition: &Definition, level: Level) -> Approval {
        let s = &self.settings;
        let on = [
            (&KICK, s.kick_approval()),
            (&BAN, s.ban_approval()),
            (&DEMOTE, s.demote_approval()),
        ]
        .iter()
        .any(|(action, on)| *on && action.name == definition.name);
        if on && level < Level::Admin {
            Approval::Needed
        } else {
            Approval::NotNeeded
        }
    }

    // Posts the request, and answers the officer who asked in place of the question or form.
    pub(in crate::bridge) fn ask_approval(
        &mut self,
        mut request: OfficerAction,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        let Some(interaction) = reply.interaction().cloned() else {
            return vec![];
        };
        let title = request.definition.title;
        let answer = |card| match reply {
            Reply::Card {
                panel,
                card: opened,
                ..
            } => Action::ShowOnCard {
                panel,
                card: opened,
                answer: card,
            },
            Reply::NameCheck(_) => Action::Respond {
                interaction: interaction.clone(),
                response: Response::UpdateCard(card),
            },
            Reply::Deferred(_) => Action::EditResponse {
                token: interaction.token.clone(),
                card,
            },
            _ => Action::Respond {
                interaction: interaction.clone(),
                response: Response::PrivateCard(card),
            },
        };
        let Some(channel) = self.access().officer_or_log_channel() else {
            let text = match self.settings.officer_channel() {
                Some(channel) => format!(
                    "Another officer must approve this, but the bot can't post in <#{channel}>. \
                     Ask an admin to let the bot view and post there."
                ),
                None => "Another officer must approve this, but there is no officer channel. \
                         Ask an admin to set one."
                    .into(),
            };
            return vec![
                answer(failure_card(title, &text)),
                request.audit(&text, RED),
            ];
        };
        let id = interaction.id;
        let until = unix(self.wall_time(now) + APPROVAL_TIME);
        let text = format!(
            "<@{}> asks for {}. Another officer can approve it until <t:{until}:f>.",
            request.officer.asker.id, request.command
        );
        let post = Post::Card {
            channel,
            card: Card {
                buttons: vec![
                    Button {
                        id: format!("{APPROVE}{id}"),
                        label: "Approve",
                        danger: true,
                        emoji: None,
                        disabled: false,
                    },
                    Button {
                        id: format!("{DENY}{id}"),
                        label: "Deny",
                        danger: false,
                        emoji: None,
                        disabled: false,
                    },
                ],
                ..Card::titled(title, &text, YELLOW)
            },
        };
        let (_, post) = self.posts.post(Owner::Approval(id), post);
        if let Lookup::NotNeeded(uuid) = &mut request.lookup {
            *uuid = self.uuid_of(&request.player);
        }
        self.moderation
            .approvals
            .insert(id, (request, now + APPROVAL_TIME, None));
        let text = format!("Another officer must approve this. The request is in <#{channel}>.");
        vec![answer(Card::titled(title, &text, YELLOW)), post]
    }

    // The request is on a message that the officers share, so the press checks who pressed.
    pub(in crate::bridge) fn approval_pressed(
        &mut self,
        press: ButtonPress,
        approved: bool,
        id: &str,
        now: Instant,
    ) -> Vec<Action> {
        let ButtonPress {
            interaction,
            user,
            roles,
            ..
        } = press;
        let refuse = |text: &str| {
            vec![Action::Respond {
                interaction: interaction.clone(),
                response: Response::PrivateCard(failure_card("Approval", text)),
            }]
        };
        if self.level_of(&roles) < Level::Officer {
            return refuse("Only officers and admins can answer this request.");
        }
        let id = id.parse().ok();
        // An ended request leaves through the tick, which tells the officer who asked.
        let Some(id) = id.filter(|id| {
            self.moderation
                .approvals
                .get(id)
                .is_some_and(|(_, expires, _)| now < *expires)
        }) else {
            return vec![Action::Respond {
                interaction,
                response: Response::UpdateCard(failure_card("Approval", "This request ended.")),
            }];
        };
        if self.moderation.approvals[&id].0.officer.asker.id == user {
            return refuse("Another officer or an admin must answer your request.");
        }
        let (mut request, expires, post) = self
            .moderation
            .approvals
            .remove(&id)
            .expect("the request is still pending");
        let saved = post.map(|_| self.save_approvals());
        let title = request.definition.title;
        let update = |text: &str, color| Action::Respond {
            interaction: interaction.clone(),
            response: Response::UpdateCard(Card::titled(title, text, color)),
        };
        if !approved {
            let text = format!("<@{user}> denied {}.", request.command);
            let told = format!("<@{user}> denied your request for {}.", request.command);
            let mut actions = vec![
                update(&text, RED),
                request.audit(&format!("Denied by <@{user}>."), RED),
                request.tell_officer(told),
            ];
            actions.extend(saved);
            return actions;
        }
        if matches!(request.work, Work::InGame(_)) && !self.connections.minecraft() {
            self.moderation
                .approvals
                .insert(id, (request, expires, post));
            return refuse(NOT_CONNECTED);
        }
        request.approval = Approval::By(user);
        let mut actions = self.pass_gates(request, Reply::Approved(interaction), now);
        actions.extend(saved);
        actions
    }

    pub(in crate::bridge) fn expired_approvals(&mut self, now: Instant) -> Vec<Action> {
        let expired: Vec<NonZeroU64> = self
            .moderation
            .approvals
            .iter()
            .filter(|(_, (_, expires, _))| now >= *expires)
            .map(|(&id, _)| id)
            .collect();
        let ended: Vec<Waiting> = expired
            .into_iter()
            .filter_map(|id| self.moderation.approvals.remove(&id))
            .collect();
        let posted = ended.iter().any(|(_, _, post)| post.is_some());
        let mut actions: Vec<Action> = ended
            .into_iter()
            .flat_map(|(request, _, _)| {
                let told = format!(
                    "Nobody approved your request for {} within 24 hours.",
                    request.command
                );
                [request.audit(ENDED, YELLOW), request.tell_officer(told)]
            })
            .collect();
        if posted {
            actions.push(self.save_approvals());
        }
        actions
    }

    pub(in crate::bridge) fn approval_posted(
        &mut self,
        request: NonZeroU64,
        message: Option<MessageRef>,
    ) -> Vec<Action> {
        let waiting = self.moderation.approvals.get_mut(&request);
        let Some(((_, _, post), message)) = waiting.zip(message) else {
            return vec![];
        };
        *post = Some(message);
        vec![self.save_approvals()]
    }

    fn save_approvals(&self) -> Action {
        let mut pending: Vec<PendingApproval> = self
            .moderation
            .approvals
            .values()
            .filter_map(|(request, _, post)| {
                Some(PendingApproval {
                    post: (*post)?,
                    officer: request.officer.asker.id,
                    command: request.command.clone(),
                    player_uuid: request.player_uuid(),
                })
            })
            .collect();
        pending.sort_by_key(|kept| kept.post.message);
        Action::Save(Part::PendingApprovals(pending))
    }

    // A request does not survive a restart, so the start ends each one from before it.
    pub(in crate::bridge) fn end_kept_approvals(&mut self) -> Vec<Action> {
        let kept = std::mem::take(&mut self.moderation.kept_approvals);
        if kept.is_empty() {
            return vec![];
        }
        let mut actions = Vec::new();
        for request in kept {
            let name = request.command.trim_start_matches('/').split(' ').next();
            let title = name
                .and_then(find)
                .map_or("Approval", |command| command.title);
            let told = format!(
                "The bridge restarted, so your request for {} ended and did not run. Run the \
                 command again if it is still needed.",
                request.command
            );
            let ended = "The bridge restarted, so the request ended.";
            let entry = match request.player_uuid {
                Some(uuid) => {
                    let facts = [
                        ("Player", escaped(self.shown_name(&uuid))),
                        ("By", format!("<@{}>", request.officer)),
                    ];
                    moderation_entry(title, ended, YELLOW, Some(uuid), &facts)
                }
                None => Action::audit(audit_entry(
                    title,
                    request.officer,
                    &request.command,
                    ended,
                    YELLOW,
                )),
            };
            actions.extend([
                Action::EditMessage {
                    message: request.post,
                    card: Card::titled(title, RESTARTED, YELLOW),
                    enabled: true,
                },
                entry,
                Action::DirectMessage {
                    member: request.officer,
                    card: Card::new(RED, request.player_uuid, vec![told], Vec::new()),
                },
            ]);
        }
        actions.push(self.save_approvals());
        actions
    }
}
