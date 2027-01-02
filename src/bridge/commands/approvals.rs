use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::approval_cards::{Answerer, RequestCard, Shown, restarted};
use super::{Definition, Level, guild};
use crate::bridge::audit_entries::request_expired;
use crate::bridge::cards::{RED, YELLOW, unix};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::editable_post::EditablePost;
use crate::bridge::guild_commands::Outcome;
use crate::bridge::head_emojis::HEAD_GAP;
use crate::bridge::head_places::in_code;
use crate::bridge::officer_actions::{Lookup, OfficerAction, Work};
use crate::bridge::officer_answers::{HypixelAnswer, answer_card};
use crate::bridge::officer_replies::Reply;
use crate::bridge::posts::Owner;
use crate::bridge::refusals::HOURGLASS;
use crate::bridge::runner::STOPPED;
use crate::bridge::{Action, Core, MessageRef, Part, PlayerUuid, Post, Press, Response};

const APPROVAL_TIME: Duration = Duration::from_secs(24 * 3600);
const ENDED: &str = "Nobody approved it within 24 hours";
const ALREADY_ENDED: &str = "This request already ended.";
pub(super) const APPROVE: &str = "approve:";
pub(super) const DENY: &str = "deny:";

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

struct Open {
    action: OfficerAction,
    expires: Instant,
    card: RequestCard,
}

// The approval requests, by the ID of the interaction that asked.
#[derive(Default)]
pub(in crate::bridge) struct Approvals {
    // Those that wait for a second officer.
    open: HashMap<NonZeroU64, Open>,
    // The cards of approved requests whose action has not ended.
    approved: HashMap<NonZeroU64, RequestCard>,
    // Requests from before a restart, which the start ends.
    kept: Vec<PendingApproval>,
}

impl Approvals {
    pub(super) fn new(kept: Vec<PendingApproval>) -> Self {
        Self {
            kept,
            ..Self::default()
        }
    }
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
            let (answer, _) = self.answer_in_place(reply, self.refusal(text.as_str()));
            return answer
                .into_iter()
                .chain([request.refused_entry(&text)])
                .collect();
        };
        let expires = now + APPROVAL_TIME;
        let mut card = RequestCard::new(&request, self.wall_time(expires));
        let post = Post::Card {
            channel,
            card: card.draw(&Shown::Open(id)),
        };
        let (tag, post) = self.posts.post(Owner::Approval(id), post);
        card.post = Some(EditablePost::new(tag));
        let open = Open {
            action: request,
            expires,
            card,
        };
        self.moderation.approvals.open.insert(id, open);
        let text = format!(
            "{HOURGLASS}{HEAD_GAP}Another officer must approve this. The request is in <#{channel}>."
        );
        let (answer, _) = self.answer_in_place(reply, answer_card(text, YELLOW));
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
        let respond = |response| Action::Respond {
            interaction: interaction.clone(),
            response,
        };
        let refuse = |core: &Self, text: &str| {
            let card = core.refusal(text);
            vec![respond(Response::PrivateCard(card))]
        };
        if self.level_of(user, &roles) < Level::Officer {
            return refuse(self, "Only officers and admins can answer this request.");
        }
        let id = id.parse().ok();
        let open = id.and_then(|id| Some((id, self.moderation.approvals.open.get(&id)?)));
        // An ended request leaves through the tick, which tells the officer who asked.
        let Some((id, Open { action, .. })) = open.filter(|(_, open)| now < open.expires) else {
            return refuse(self, ALREADY_ENDED);
        };
        if action.officer.asker.id == user {
            return refuse(
                self,
                "Another officer or an admin must answer your request.",
            );
        }
        if self.level_for(user, &roles, action.definition) < action.definition.level {
            let name = action.definition.name;
            let text = format!(
                "Your roles can't use `/{name}`, so another officer or an admin must answer this request."
            );
            return refuse(self, &text);
        }
        if approved && matches!(action.work, Work::InGame(_)) && !self.connections.minecraft() {
            return refuse(self, NOT_CONNECTED);
        }
        let open = self.moderation.approvals.open.remove(&id);
        let Open {
            mut action,
            expires,
            mut card,
        } = open.expect("the request is still open");
        let answerer = Answerer {
            by: user,
            at: self.wall_time(now),
        };
        let kept = card.message().is_some();
        let mut actions = vec![respond(Response::Unchanged)];
        if approved {
            action.approval = Approval::By(user);
            card.approved = Some(answerer);
            self.moderation.approvals.approved.insert(id, card);
            actions.extend(self.pass_gates(action, Reply::Approved(id), now));
        } else {
            let told = format!(
                "<@{user}> denied {}, so it didn't run.",
                command_in_code(action.command.plain())
            );
            actions.extend(card.end(&Shown::Denied(answerer), &mut self.posts));
            actions.extend([
                action.denied_entry(user),
                self.tell_officer(&action, expires, "was denied", &told),
            ]);
        }
        actions.extend(kept.then(|| self.save_approvals()));
        actions
    }

    pub(in crate::bridge) fn approved_runs(&mut self, id: NonZeroU64) -> Option<Action> {
        let card = self.moderation.approvals.approved.get_mut(&id)?;
        card.edit(&Shown::Running)
    }

    fn end_approved(&mut self, id: NonZeroU64, shown: &Shown) -> Option<Action> {
        let card = self.moderation.approvals.approved.remove(&id)?;
        card.end(shown, &mut self.posts)
    }

    // Why is Discord text.
    pub(in crate::bridge) fn approved_failed(
        &mut self,
        id: NonZeroU64,
        why: String,
    ) -> Option<Action> {
        self.end_approved(id, &Shown::Failed(why))
    }

    pub(in crate::bridge) fn approved_banned(
        &mut self,
        id: NonZeroU64,
        until: String,
    ) -> Option<Action> {
        self.end_approved(id, &Shown::Banned(until))
    }

    pub(in crate::bridge) fn approved_answered(
        &mut self,
        id: NonZeroU64,
        action: &OfficerAction,
        line: &str,
        outcome: &Outcome,
    ) -> Option<Action> {
        let shown = match outcome {
            Outcome::Answered(_) => {
                let answer = HypixelAnswer::new(action, line);
                Shown::Done {
                    player: answer.ranked_player(),
                    // The member's rank can change before the approval of a /setrank.
                    promoted: line.contains(" was promoted from "),
                    color: (guild::of(action.definition).success)(&answer).1,
                }
            }
            // Hypixel may have run a line that went out before the stop.
            Outcome::Failed(why) if why == STOPPED => Shown::NoAnswer,
            Outcome::Failed(why) | Outcome::Forbidden(why) => {
                Shown::Failed(OutsideText::from(why).to_string())
            }
            Outcome::NoAnswer => Shown::NoAnswer,
        };
        self.end_approved(id, &shown)
    }

    pub(in crate::bridge) fn expired_approvals(&mut self, now: Instant) -> Vec<Action> {
        let open = &mut self.moderation.approvals.open;
        let ended: Vec<Open> = open
            .extract_if(|_, open| now >= open.expires)
            .map(|(_, open)| open)
            .collect();
        let kept = ended.iter().any(|open| open.card.message().is_some());
        let mut actions = Vec::new();
        for open in ended {
            let Open {
                action,
                expires,
                card,
            } = open;
            self.left_open(&action);
            let told = format!(
                "Nobody approved {} within 24 hours, so it didn't run.",
                command_in_code(action.command.plain())
            );
            let officer = action.officer.asker.id;
            actions.extend(card.end(&Shown::Expired, &mut self.posts));
            actions.extend([
                request_expired(&action.command, officer, action.player_uuid(), ENDED),
                self.tell_officer(&action, expires, "expired", &told),
            ]);
        }
        if kept {
            actions.push(self.save_approvals());
        }
        actions
    }

    pub(in crate::bridge) fn approval_posted(
        &mut self,
        request: NonZeroU64,
        message: Option<MessageRef>,
    ) -> Vec<Action> {
        let approvals = &mut self.moderation.approvals;
        if let Some(Open { card, .. }) = approvals.open.get_mut(&request) {
            card.named(message);
            return match message {
                Some(_) => vec![self.save_approvals()],
                None => vec![],
            };
        }
        let card = approvals.approved.get_mut(&request);
        let edit = card.and_then(|card| card.named(message));
        edit.into_iter().collect()
    }

    // Nobody can answer the request now, so it ends after its 24 hours, as usual.
    pub(in crate::bridge) fn approval_posts_deleted(
        &mut self,
        messages: &[NonZeroU64],
    ) -> Vec<Action> {
        let approvals = &mut self.moderation.approvals;
        for card in approvals.approved.values_mut() {
            card.deleted(messages);
        }
        let mut deleted = false;
        for open in approvals.open.values_mut() {
            deleted |= open.card.deleted(messages);
        }
        if !deleted {
            return vec![];
        }
        vec![self.save_approvals()]
    }

    fn save_approvals(&self) -> Action {
        let open = self.moderation.approvals.open.values();
        let mut pending: Vec<PendingApproval> = open
            .filter_map(|Open { action, card, .. }| {
                Some(PendingApproval {
                    post: card.message()?,
                    officer: action.officer.asker.id,
                    command: action.command.plain().into(),
                    player_uuid: action.player_uuid(),
                })
            })
            .collect();
        pending.sort_by_key(|kept| kept.post.message);
        Action::Save(Part::PendingApprovals(pending))
    }

    // A request does not survive a restart, so the start ends each one from before it.
    pub(in crate::bridge) fn end_kept_approvals(&mut self) -> Vec<Action> {
        let kept = std::mem::take(&mut self.moderation.approvals.kept);
        if kept.is_empty() {
            return vec![];
        }
        let guild = self.kept_guild_in_dm();
        let mut actions = Vec::new();
        for request in kept {
            let command = OutsideText::from(&request.command);
            let told = format!(
                "### Your request in {guild} ended\nThe bridge restarted, so {} didn't run. \
                 If it's still needed, run it again.",
                command_in_code(&request.command)
            );
            let post = EditablePost::from_store(request.post);
            actions.extend(post.end(restarted(&request), &mut self.posts));
            actions.extend([
                request_expired(
                    &command,
                    request.officer,
                    request.player_uuid,
                    "The bridge restarted",
                ),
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
