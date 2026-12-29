use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::GREEN;
use super::commands::{self, Level, failure_card};
use super::{
    Action, Block, Card, Core, Link, MessageRef, Panel, PanelButton, PanelResponse, Part,
    PlayerUuid, PostOutcome, Press, Requester, Response, Style,
};

// The buttons of a link notice, whose IDs hold the link that the notice is about, so they work
// after a restart and never act on a later link.
const PREFIX: &str = "link-notice:";

// The reply in the channel names the member to everyone there, so it goes after this long.
const REPLY_TIME: Duration = Duration::from_secs(5 * 60);

// Members open their DMs at any time, and Discord does not tell the bot, so a member whose DM
// Discord refused gets another try after this long.
const DM_RETRY: Duration = Duration::from_secs(24 * 3600);

// The notices about the links of auto-link, and those that version 0.1.10 and older made from the
// members' Hypixel profiles without asking.
#[derive(Default)]
pub struct LinkNotices {
    // Links that their members have not heard about yet.
    pub(super) waiting: Vec<Link>,
    // When Discord last refused a DM to each member.
    refused_dms: HashMap<NonZeroU64, Instant>,
    replies: Vec<ChannelReply>,
}

impl LinkNotices {
    pub(super) fn new(waiting: Vec<Link>) -> Self {
        Self {
            waiting,
            ..Self::default()
        }
    }

    // One notice waits for each member, about their last link.
    pub(super) fn add(&mut self, link: Link) -> Action {
        self.waiting.retain(|notice| notice.discord != link.discord);
        self.waiting.push(link);
        Action::Save(Part::LinkNotices(self.waiting.clone()))
    }
}

// The message in the channel in place of a DM that did not go out.
struct ChannelReply {
    link: Link,
    message: MessageRef,
    due: Instant,
}

#[derive(Default)]
pub(super) struct StoppingReplies {
    pub(super) saves: Vec<Action>,
    pub(super) deletes: Vec<Action>,
}

// The Unlink button of the notices that version 0.1.3 and older posted, with the member of the link.
const NOTICE_UNLINK: &str = "unlink:";

pub(super) fn old_notice_button(id: &str) -> Option<&str> {
    id.strip_prefix(NOTICE_UNLINK)
}

pub(super) enum NoticeAction {
    Show,
    Keep,
    Unlink,
}

pub(super) struct NoticeButton {
    action: NoticeAction,
    link: Link,
}

impl NoticeButton {
    pub(super) fn parse(id: &str) -> Option<Self> {
        let mut parts = id.strip_prefix(PREFIX)?.splitn(3, ':');
        let action = match parts.next()? {
            "show" => NoticeAction::Show,
            "keep" => NoticeAction::Keep,
            "unlink" => NoticeAction::Unlink,
            _ => return None,
        };
        let link = Link {
            discord: parts.next()?.parse().ok()?,
            uuid: PlayerUuid::parse(parts.next()?)?,
        };
        Some(Self { action, link })
    }
}

fn button(action: NoticeAction, link: &Link) -> PanelButton {
    let (name, label, style) = match action {
        NoticeAction::Show => ("show", "Show", Style::Primary),
        NoticeAction::Keep => ("keep", "Keep link", Style::Success),
        NoticeAction::Unlink => ("unlink", "Unlink", Style::Secondary),
    };
    PanelButton {
        id: format!("{PREFIX}{name}:{}:{}", link.discord, link.uuid),
        label: label.into(),
        style,
        disabled: false,
    }
}

fn panel(text: String, buttons: Vec<PanelButton>) -> Panel {
    Panel {
        color: GREEN,
        blocks: vec![Block::Text(text), Block::Buttons(buttons)],
    }
}

// Everyone in the channel sees it, so it names neither the player nor the reason. It names the
// member, because without Read Message History it goes as a post and not as a reply.
fn channel_reply(link: &Link) -> Panel {
    panel(
        format!(
            "<@{}>, I have a note for you about your Minecraft account.",
            link.discord
        ),
        vec![button(NoticeAction::Show, link)],
    )
}

impl Core {
    // The member hears about the link when they next speak, so they see it then.
    // A link that changed since then needs no notice.
    pub(super) fn link_notice(
        &mut self,
        member: NonZeroU64,
        server: Option<NonZeroU64>,
        origin: MessageRef,
        now: Instant,
    ) -> Vec<Action> {
        let Some(at) = self
            .link_notices
            .waiting
            .iter()
            .position(|link| link.discord == member)
        else {
            return vec![];
        };
        let link = self.link_notices.waiting.remove(at);
        let mut actions = vec![Action::Save(Part::LinkNotices(
            self.link_notices.waiting.clone(),
        ))];
        if self.links.of_discord(member) == Some(&link) {
            // A DM shows no server, so a link to the member's message says where it comes from.
            let below = server.map(|server| {
                format!(
                    "-# Sent because of your message in https://discord.com/channels/{server}/{}/{}",
                    origin.channel, origin.message
                )
            });
            let refused = (self.link_notices.refused_dms.get(&member))
                .is_some_and(|at| now.duration_since(*at) < DM_RETRY);
            actions.push(Action::LinkNotice {
                panel: self.private_notice(&link),
                channel_panel: channel_reply(&link),
                link,
                below,
                dm: !refused,
                channel: origin.channel,
                message: Some(origin.message),
            });
        }
        actions
    }
    // The notice itself, which only the member sees.
    fn private_notice(&self, link: &Link) -> Panel {
        let player = self.link_name(link);
        panel(
            format!(
                "### Link\nYou're now linked to **{player}**, because their Hypixel profile names your Discord account. Not you? Press Unlink."
            ),
            vec![
                button(NoticeAction::Keep, link),
                button(NoticeAction::Unlink, link),
            ],
        )
    }

    pub(super) fn notice_pressed(&mut self, press: Press, pressed: NoticeButton) -> Vec<Action> {
        let NoticeButton { action, link } = pressed;
        let title = commands::link::LINK.title;
        let interaction = press.interaction;
        let private = |card| Action::Respond {
            interaction: interaction.clone(),
            response: Response::PrivateCard(card),
        };
        if link.discord != press.user {
            let text = format!(
                "This button is for <@{}>. Run /link to see your own link.",
                link.discord
            );
            return vec![private(failure_card(title, &text))];
        }
        let outdated = self.outdated(&link).map(|text| failure_card(title, &text));
        let replace = |card| Action::Respond {
            interaction: interaction.clone(),
            response: Response::UpdateCard(card),
        };
        let mut actions = match (action, outdated) {
            (NoticeAction::Show, outdated) => {
                let shown = match outdated {
                    Some(card) => private(card),
                    None => Action::PanelRespond {
                        interaction: interaction.clone(),
                        response: PanelResponse::Private(self.private_notice(&link)),
                    },
                };
                if let Some(reply) = press.message {
                    self.notice_replies_deleted(&[reply.message]);
                }
                let delete = press.message.and_then(|reply| self.delete_reply(reply));
                std::iter::once(shown).chain(delete).collect()
            }
            (_, Some(card)) => vec![replace(card)],
            (NoticeAction::Keep, None) => {
                let text = format!("The link to {} stays.", self.link_name(&link));
                vec![replace(Card::titled(title, &text, GREEN))]
            }
            (NoticeAction::Unlink, None) => {
                let mut actions = vec![replace(self.removed_card(&link))];
                actions.extend(self.remove_link(&link));
                actions
            }
        };
        actions.extend(self.end_waiting_notice(&link));
        actions
    }

    // An old notice in a channel is public, so only its member may use its button.
    pub(super) fn old_notice_pressed(
        &mut self,
        press: Press,
        member: &str,
        now: Instant,
    ) -> Vec<Action> {
        if member != press.user.to_string() {
            return vec![Action::Respond {
                interaction: press.interaction,
                response: Response::PrivateCard(commands::failure_card(
                    commands::unlink::UNLINK.title,
                    &format!(
                        "This button is for <@{member}>. Run /unlink to remove your own link."
                    ),
                )),
            }];
        }
        let requester = Requester::press(press.interaction);
        self.unlink(press.user, Level::Everyone, None, requester, now)
    }

    pub(super) fn link_notice_failed(
        &mut self,
        link: Link,
        refused: bool,
        reply: PostOutcome,
        now: Instant,
    ) -> Vec<Action> {
        if refused {
            self.link_notices.refused_dms.insert(link.discord, now);
        }
        match reply {
            PostOutcome::Message(message) => {
                self.link_notices.replies.push(ChannelReply {
                    link,
                    message,
                    due: now + REPLY_TIME,
                });
                vec![]
            }
            PostOutcome::WithoutId => vec![],
            PostOutcome::Failed => self.notice_waits_again(link).into_iter().collect(),
        }
    }

    // A notice that reached no one waits for the member's next message again, unless the link
    // changed since.
    fn notice_waits_again(&mut self, link: Link) -> Option<Action> {
        let notices = &mut self.link_notices.waiting;
        if self.links.of_discord(link.discord) != Some(&link)
            || notices.iter().any(|notice| notice.discord == link.discord)
        {
            return None;
        }
        notices.push(link);
        Some(Action::Save(Part::LinkNotices(notices.clone())))
    }

    // A reply that outlived a stop leaves its notice waiting, and a press on it answers both.
    fn end_waiting_notice(&mut self, link: &Link) -> Option<Action> {
        let notices = &mut self.link_notices.waiting;
        let at = notices.iter().position(|notice| notice == link)?;
        notices.remove(at);
        Some(Action::Save(Part::LinkNotices(notices.clone())))
    }

    // A reply in a channel that the bot lost goes once the access is back.
    pub(super) fn expire_notice_replies(&mut self, now: Instant) -> Vec<Action> {
        let mut deletes = Vec::new();
        for reply in std::mem::take(&mut self.link_notices.replies) {
            let delete = (now >= reply.due)
                .then(|| self.delete_reply(reply.message))
                .flatten();
            match delete {
                Some(delete) => deletes.push(delete),
                None => self.link_notices.replies.push(reply),
            }
        }
        deletes
    }

    // The replies are not kept over a restart, so a stop deletes them, and their notices wait for
    // the members' next messages.
    pub(super) fn stopping_notice_replies(&mut self) -> StoppingReplies {
        let mut stopping = StoppingReplies::default();
        for ChannelReply { link, message, .. } in std::mem::take(&mut self.link_notices.replies) {
            stopping.deletes.extend(self.delete_reply(message));
            stopping.saves.extend(self.notice_waits_again(link));
        }
        stopping
    }

    fn delete_reply(&self, message: MessageRef) -> Option<Action> {
        (self.access().can_edit_in(message.channel)).then_some(Action::DeleteMessage { message })
    }

    pub(super) fn notice_replies_deleted(&mut self, messages: &[NonZeroU64]) {
        (self.link_notices.replies).retain(|reply| !messages.contains(&reply.message.message));
    }

    // What the notice about this link says once the member has another link or none.
    fn outdated(&self, link: &Link) -> Option<String> {
        match self.links.of_discord(link.discord) {
            Some(now) if now == link => None,
            Some(now) => Some(format!(
                "Your link changed. You're linked to {} now. Run /unlink to remove it.",
                self.link_name(now)
            )),
            None => Some("You aren't linked anymore. Run /link to link your account.".into()),
        }
    }
}
