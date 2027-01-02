use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::moderation::Waiting;
use super::{Definition, Level, audit_entry, failure_card, find};
use crate::bridge::audit_entries::moderation_entry;
use crate::bridge::cards::{RED, YELLOW, unix};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::deleted_messages::forget_deleted;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::head_places::in_code;
use crate::bridge::officer_actions::{Lookup, OfficerAction, Work};
use crate::bridge::officer_replies::Reply;
use crate::bridge::posts::Owner;
use crate::bridge::{
    Action, Button, ButtonKind, Card, Core, MessageRef, Part, PlayerUuid, Post, Press, Response,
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
    pub player_uuid: Option<PlayerUuid>,
}

impl OfficerAction {
    pub(in crate::bridge) fn player_uuid(&self) -> Option<PlayerUuid> {
        match self.lookup {
            Lookup::Found(uuid) | Lookup::NotNeeded(Some(uuid)) => Some(uuid),
            _ => None,
        }
    }
}

// A code mark would end the code, and an escape shows as typed there.
fn command_in_code(command: &str) -> String {
    format!("`{}`", in_code(command).replace('`', "'"))
}

impl Core {
    // The officer who asked hears it in a DM, because the reply to the command is long gone.
    fn tell_officer(
        &self,
        request: &OfficerAction,
        expires: Instant,
        end: &str,
        text: &str,
    ) -> Action {
        let guild = self.guild_in_dm();
        let requested = unix(self.wall_time(expires - APPROVAL_TIME));
        let sections = vec![
            format!("### Your request in {guild} {end}\n{text}"),
            format!("-# Requested <t:{requested}:f>"),
        ];
        Action::DirectMessage {
            member: request.officer.asker.id,
            card: self.direct_message(RED, sections, Vec::new()),
        }
    }

    // Admins need no approval.
    pub(in crate::bridge) fn approval(&self, definition: &Definition, level: Level) -> Approval {
        let on = definition
            .approval
            .is_some_and(|setting| setting(&self.settings));
        if on && level < Level::Admin {
            Approval::Needed
        } else {
            Approval::NotNeeded
        }
    }

    // Posts the request, and answers the officer who asked in place of the question or form.
    pub(in crate::bridge) fn ask_approval(
        &mut self,
        request: OfficerAction,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        let Some(id) = reply.asks() else {
            return vec![];
        };
        let title = request.definition.title;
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
            let (answer, _) = self.answer_in_place(reply, failure_card(title, &text));
            return answer
                .into_iter()
                .chain([request.audit(&text, RED)])
                .collect();
        };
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
                        kind: ButtonKind::Red,
                        emoji: None,
                        disabled: false,
                    },
                    Button {
                        id: format!("{DENY}{id}"),
                        label: "Deny",
                        kind: ButtonKind::Grey,
                        emoji: None,
                        disabled: false,
                    },
                ],
                ..Card::titled(title, &text, YELLOW)
            },
        };
        let (_, post) = self.posts.post(Owner::Approval(id), post);
        self.moderation
            .approvals
            .insert(id, (request, now + APPROVAL_TIME, None));
        let text = format!("Another officer must approve this. The request is in <#{channel}>.");
        let (answer, _) = self.answer_in_place(reply, Card::titled(title, &text, YELLOW));
        answer.into_iter().chain([post]).collect()
    }

    // The request is on a message that the officers share, so the press checks who pressed.
    pub(in crate::bridge) fn approval_pressed(
        &mut self,
        press: Press,
        approved: bool,
        id: &str,
        now: Instant,
    ) -> Vec<Action> {
        let Press {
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
        if self.level_of(user, &roles) < Level::Officer {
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
        let request = &self.moderation.approvals[&id].0;
        if request.officer.asker.id == user {
            return refuse("Another officer or an admin must answer your request.");
        }
        if self.level_for(user, &roles, request.definition) < request.definition.level {
            let name = request.definition.name;
            return refuse(&format!(
                "Your roles can't use /{name}, so another officer or an admin must answer this request."
            ));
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
            let command = &request.command;
            let text = format!("<@{user}> denied {command}.");
            let told = format!(
                "<@{user}> denied {}, so it didn't run.",
                command_in_code(command.plain())
            );
            let mut actions = vec![
                update(&text, RED),
                request.audit(&format!("Denied by <@{user}>."), RED),
                self.tell_officer(&request, expires, "was denied", &told),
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
        for (request, _, _) in &ended {
            self.left_open(request);
        }
        let mut actions: Vec<Action> = ended
            .into_iter()
            .flat_map(|(request, expires, _)| {
                let told = format!(
                    "Nobody approved {} within 24 hours, so it didn't run.",
                    command_in_code(request.command.plain())
                );
                [
                    request.audit(ENDED, YELLOW),
                    self.tell_officer(&request, expires, "expired", &told),
                ]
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

    // Nobody can answer the request now, so it ends after its 24 hours, as usual.
    pub(in crate::bridge) fn approval_posts_deleted(
        &mut self,
        messages: &[NonZeroU64],
    ) -> Vec<Action> {
        let posts = self.moderation.approvals.values_mut();
        if !forget_deleted(posts.map(|(_, _, post)| post), messages) {
            return vec![];
        }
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
                    command: request.command.plain().into(),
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
        let guild = self.kept_guild_in_dm();
        let mut actions = Vec::new();
        for request in kept {
            let name = request.command.trim_start_matches('/').split(' ').next();
            let title = name
                .and_then(find)
                .map_or("Approval", |command| command.title);
            let told = format!(
                "### Your request in {guild} ended\nThe bridge restarted, so {} didn't run. \
                 If it's still needed, run it again.",
                command_in_code(&request.command)
            );
            let ended = "The bridge restarted, so the request ended.";
            let entry = match request.player_uuid {
                Some(uuid) => {
                    let facts = [
                        ("Player", self.shown_name(&uuid).to_string()),
                        ("By", format!("<@{}>", request.officer)),
                    ];
                    moderation_entry(title, ended, YELLOW, Some(uuid), &facts)
                }
                None => Action::audit(audit_entry(
                    title,
                    request.officer,
                    &OutsideText::from(&request.command).to_string(),
                    ended,
                    YELLOW,
                )),
            };
            actions.extend([
                Action::EditMessage {
                    message: request.post,
                    card: Card::titled(title, RESTARTED, YELLOW),
                    enabled: true,
                    pings: Vec::new(),
                },
                entry,
                Action::DirectMessage {
                    member: request.officer,
                    card: self.direct_message(RED, vec![told], Vec::new()),
                },
            ]);
        }
        actions.push(self.save_approvals());
        actions
    }
}
