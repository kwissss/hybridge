use super::cards::GREEN;
use super::commands::{self, failure_card};
use super::{
    Action, Block, Card, Core, Link, Panel, PanelButton, PanelResponse, PlayerUuid, Press,
    Response, Style,
};

// The buttons of an auto-link's notice, whose IDs hold the link that the notice is about, so they
// work after a restart and never act on a later link.
const PREFIX: &str = "link-notice:";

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
pub(super) fn channel_reply(link: &Link) -> Panel {
    panel(
        format!(
            "<@{}>, I have a note for you about your Minecraft account.",
            link.discord
        ),
        vec![button(NoticeAction::Show, link)],
    )
}

impl Core {
    // The notice itself, which only the member sees.
    pub(super) fn private_notice(&self, link: &Link) -> Panel {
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
        if link.discord != press.user {
            let text = format!(
                "This button is for <@{}>. Run /link to see your own link.",
                link.discord
            );
            return vec![Action::Respond {
                interaction,
                response: Response::PrivateCard(failure_card(title, &text)),
            }];
        }
        let outdated = self.outdated(&link).map(|text| failure_card(title, &text));
        let replace = |card| Action::Respond {
            interaction: interaction.clone(),
            response: Response::UpdateCard(card),
        };
        match (action, outdated) {
            (NoticeAction::Show, outdated) => {
                let shown = match outdated {
                    Some(card) => Action::Respond {
                        interaction,
                        response: Response::PrivateCard(card),
                    },
                    None => Action::PanelRespond {
                        interaction,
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
        }
    }

    // What the notice about this link says once the member has another link or none.
    fn outdated(&self, link: &Link) -> Option<String> {
        match self.links.of_discord(link.discord) {
            Some(now) if now == link => None,
            Some(now) => Some(format!(
                "Your link changed. You're linked to {} now. Run /unlink to remove it.",
                self.link_name(now)
            )),
            None => Some("You aren't linked any more. Run /link to link your account.".into()),
        }
    }
}
