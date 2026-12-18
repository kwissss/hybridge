use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::bans::BAN;
use super::guild::{DEMOTE, KICK};
use super::moderation::{ModerationRequest, Waiting, audit};
use super::{Definition, Level, audit_embed, failure_embed, find, result_embed};
use crate::bridge::bans::BanFinding;
use crate::bridge::bans::BanRequest;
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::embeds::{RED, YELLOW, unix};
use crate::bridge::posts::Owner;
use crate::bridge::{
    Action, Button, ButtonPress, Card, Core, Embed, Interaction, MessageRef, Part, Post, Response,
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
    pub player: String,
}

// An officer's action that waits in the officer channel for a second officer.
pub enum ApprovalRequest {
    Guild(ModerationRequest),
    // The ban, and the player for its lookup.
    Ban(BanRequest, String),
}

impl ApprovalRequest {
    fn officer(&self) -> NonZeroU64 {
        match self {
            ApprovalRequest::Guild(request) => request.officer,
            ApprovalRequest::Ban(request, _) => request.officer,
        }
    }

    fn title(&self) -> &'static str {
        match self {
            ApprovalRequest::Guild(request) => request.definition.title,
            ApprovalRequest::Ban(..) => BAN.title,
        }
    }

    fn command(&self) -> &str {
        match self {
            ApprovalRequest::Guild(request) => &request.command,
            ApprovalRequest::Ban(request, _) => &request.command,
        }
    }

    fn player(&self) -> &str {
        match self {
            ApprovalRequest::Guild(request) => &request.player,
            ApprovalRequest::Ban(_, player) => player,
        }
    }

    fn audit(&self, reply: &str, color: u32) -> Action {
        match self {
            ApprovalRequest::Guild(request) => audit(request, reply, color),
            ApprovalRequest::Ban(request, _) => Action::audit(audit_embed(
                BAN.title,
                request.officer,
                &request.command,
                reply,
                color,
            )),
        }
    }

    // The officer who asked hears it in a DM, because the reply to the command is long gone.
    fn tell_officer(&self, text: String) -> Action {
        Action::DirectMessage {
            member: self.officer(),
            card: Card::new(RED, Some(self.player()), vec![text], Vec::new()),
        }
    }
}

impl Core {
    // Admins need no approval.
    pub(in crate::bridge) fn approval(&self, definition: &Definition, level: Level) -> Approval {
        let s = &self.settings;
        let on = [
            (&KICK, s.kick_approval),
            (&BAN, s.ban_approval),
            (&DEMOTE, s.demote_approval),
        ]
        .iter()
        .any(|(action, on)| *on && action.name == definition.name);
        if on && level < Level::Admin {
            Approval::Needed
        } else {
            Approval::NotNeeded
        }
    }

    // Posts the request, and answers the officer who asked in the way that `respond` gives.
    pub(in crate::bridge) fn ask_approval(
        &mut self,
        request: ApprovalRequest,
        interaction: Interaction,
        respond: impl FnOnce(Embed) -> Response,
        now: Instant,
    ) -> Vec<Action> {
        let title = request.title();
        let Some(channel) = self.settings.officer_channel.or(self.settings.log_channel) else {
            let text = "Another officer must approve this, but there is no officer channel. Ask an admin to set one.";
            return vec![
                Action::Respond {
                    interaction,
                    response: respond(failure_embed(title, text)),
                },
                request.audit(text, RED),
            ];
        };
        let id = interaction.id;
        let until = unix(self.wall_time(now) + APPROVAL_TIME);
        let text = format!(
            "<@{}> asks for {}. Another officer or an admin can approve it until <t:{until}:f>.",
            request.officer(),
            request.command()
        );
        let post = Post::Embed {
            channel,
            embed: result_embed(title, &text, YELLOW),
            buttons: vec![
                Button {
                    id: format!("{APPROVE}{id}"),
                    label: "Approve",
                    danger: true,
                },
                Button {
                    id: format!("{DENY}{id}"),
                    label: "Deny",
                    danger: false,
                },
            ],
        };
        let (_, post) = self.posts.post(Owner::Approval(id), post);
        self.moderation
            .approvals
            .insert(id, (request, now + APPROVAL_TIME, None));
        let text = format!("Another officer must approve this. The request is in <#{channel}>.");
        vec![
            Action::Respond {
                interaction,
                response: respond(result_embed(title, &text, YELLOW)),
            },
            post,
        ]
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
                response: Response::Embed {
                    embed: failure_embed("Approval", text),
                    ephemeral: true,
                },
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
                response: Response::Update {
                    embed: failure_embed("Approval", "This request ended."),
                },
            }];
        };
        if self.moderation.approvals[&id].0.officer() == user {
            return refuse("Another officer or an admin must answer your request.");
        }
        let (request, expires, post) = self
            .moderation
            .approvals
            .remove(&id)
            .expect("the request is still pending");
        let saved = post.map(|_| self.save_approvals());
        let title = request.title();
        let update = |text: &str, color| Action::Respond {
            interaction: interaction.clone(),
            response: Response::Update {
                embed: result_embed(title, text, color),
            },
        };
        if !approved {
            let text = format!("<@{user}> denied {}.", request.command());
            let told = format!(
                "<@{user}> denied your request for {}, so it did not run.",
                request.command()
            );
            let mut actions = vec![
                update(&text, RED),
                request.audit(&format!("Denied by <@{user}>."), RED),
                request.tell_officer(told),
            ];
            actions.extend(saved);
            return actions;
        }
        let running = format!("<@{user}> approved it. Running {}…", request.command());
        let mut actions = match request {
            ApprovalRequest::Guild(mut request) => {
                if !self.connections.minecraft() {
                    let request = ApprovalRequest::Guild(request);
                    self.moderation
                        .approvals
                        .insert(id, (request, expires, post));
                    return refuse(NOT_CONNECTED);
                }
                // Other actions of the officer may have run since the request.
                if let Some((text, alert)) =
                    self.over_limit(request.officer, request.limit, &request.command, now)
                {
                    let shown = format!("<@{}> reached their daily limit.", request.officer);
                    let mut actions = vec![update(&shown, RED), audit(&request, &text, RED)];
                    actions.extend([alert].into_iter().chain(saved));
                    return actions;
                }
                let counted = self.count_use(request.officer, request.limit, now);
                request.approval = Approval::By(user);
                request.reply_token = interaction.token.clone();
                let mut actions = vec![update(&running, YELLOW)];
                actions.extend(counted);
                self.queue_moderation(request);
                actions
            }
            ApprovalRequest::Ban(mut request, player) => {
                request.approval = Approval::By(user);
                request.interaction = interaction.clone();
                let mut actions = vec![update(&running, YELLOW)];
                self.bans.finding.push(&player, BanFinding::Ban(request));
                actions.extend(self.find_uuid(&player, now));
                actions
            }
        };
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
                    "Nobody approved your request for {} within 24 hours, so it did not run.",
                    request.command()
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
                    officer: request.officer(),
                    command: request.command().into(),
                    player: request.player().into(),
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
            actions.extend([
                Action::EditPost {
                    message: request.post,
                    embed: result_embed(title, RESTARTED, YELLOW),
                },
                Action::audit(audit_embed(
                    title,
                    request.officer,
                    &request.command,
                    "The bridge restarted, so the request ended.",
                    YELLOW,
                )),
                Action::DirectMessage {
                    member: request.officer,
                    card: Card::new(RED, Some(&request.player), vec![told], Vec::new()),
                },
            ]);
        }
        actions.push(self.save_approvals());
        actions
    }
}
