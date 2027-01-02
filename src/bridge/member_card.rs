use std::num::NonZeroU64;
use std::time::Instant;

use super::bans::Ban;
use super::cards::{YELLOW, head, unix};
use super::commands::confirmations::{CANCELLED, check_modal};
use super::commands::{Definition, ModerationCommand};
use super::components::BUTTONS_IN_A_ROW;
use super::discord_text::OutsideText;
use super::game_permissions::GamePermission;
use super::head_places::with_heads;
use super::last_seen::Presence;
use super::member_card_buttons::{ACTIONS, Grey, footnote};
use super::member_card_control::CardControl;
use super::members_page::MembersView;
use super::officer_actions::Asker;
use super::officer_replies::Reply;
use super::panel_pages::{Answer, Area, Control};
use super::panel_view::{Block, PanelButton, Style, button};
use super::shown_name::ShownName;
use super::{Action, Card, Core, FormField, Mark, PanelResponse, PlayerUuid, Press};

// A member card that a panel shows in place of the member list.
pub(super) struct ShownCard {
    // The pick that opened the card, which its controls and the answers to its actions name.
    id: NonZeroU64,
    uuid: PlayerUuid,
    // The member who last used the card, and their roles, which grey its buttons.
    pub(super) user: NonZeroU64,
    pub(super) roles: Vec<NonZeroU64>,
    // The answer to the last action from the card.
    line: Option<String>,
    // The confirmation that the card asks for, and the name of its command.
    asks: Option<(NonZeroU64, &'static str)>,
}

fn ban_text(ban: &Ban, banned: &str) -> String {
    let ends = match ban.until {
        Some(until) => format!("ends <t:{}:R>", unix(until)),
        None => "no end".into(),
    };
    format!(
        "{banned} **Banned**, {ends}\n-# {} · by <@{}>",
        OutsideText::from(&ban.reason),
        ban.officer
    )
}

// An answer as the card shows it. The member's large head stands on the card already.
fn card_line(answer: &Card) -> String {
    with_heads(answer, |_| None).sections.join("\n")
}

impl Core {
    pub(super) fn member_picked(&mut self, panel: NonZeroU64, uuid: PlayerUuid, press: &Press) {
        let card = ShownCard {
            id: press.interaction.id,
            uuid,
            user: press.user,
            roles: press.roles.clone(),
            line: None,
            asks: None,
        };
        if let Some(view) = self.panels.view_mut::<MembersView>(panel) {
            view.card = Some(card);
        }
    }

    fn shown_card(&self, panel: NonZeroU64) -> Option<&ShownCard> {
        self.panels.view::<MembersView>(panel)?.card.as_ref()
    }

    fn shown_card_mut(&mut self, panel: NonZeroU64) -> Option<&mut ShownCard> {
        self.panels.view_mut::<MembersView>(panel)?.card.as_mut()
    }

    // The card follows the member's UUID, so a new name shows on it.
    fn card_player(&self, shown: &ShownCard) -> ShownName {
        self.shown_name(&shown.uuid)
    }

    pub(super) fn card_blocks(&self, panel: NonZeroU64) -> Option<Vec<Block>> {
        let shown = self.shown_card(panel)?;
        let uuid = shown.uuid;
        let player = self.card_player(shown);
        let facts = self.member_facts(uuid);
        let mut lines = vec![
            format!("## {player}"),
            format!(
                "Rank **{}**",
                facts
                    .rank
                    .map_or_else(|| "not known yet".into(), ToString::to_string)
            ),
        ];
        match facts.presence {
            Presence::Online => lines.push(format!("{} Online now", self.mark(Mark::Online))),
            Presence::Seen(at) => {
                let offline = self.mark(Mark::Offline);
                lines.push(format!("{offline} Seen <t:{}:R>", unix(at)));
            }
            Presence::NotSeen => {}
        }
        lines.extend(facts.week_experience());
        lines.push(match facts.link {
            Some(link) => format!("Linked to <@{}>", link.discord),
            None => "Not linked".into(),
        });
        if let Some(notice) = facts.away {
            lines.push(format!("Away until <t:{}:f>", unix(notice.until)));
            if !notice.reason.is_empty() {
                lines.push(format!("-# {}", OutsideText::from(&notice.reason)));
            }
        }
        let banned = self.mark(Mark::Banned);
        let ban_line =
            (self.bans.of(uuid)).map_or("Not banned".into(), |ban| ban_text(ban, &banned));
        let beyond_reach = self.beyond_reach(uuid);
        let mut greys = Vec::new();
        let buttons: Vec<PanelButton> = ACTIONS
            .iter()
            .map(|action| {
                let grey = self.grey(action, shown, beyond_reach);
                greys.extend(grey.map(|grey| (action, grey)));
                PanelButton {
                    disabled: grey.is_some(),
                    ..button(
                        panel,
                        CardControl::Act(action.definition.name, shown.id).control(),
                        &format!("{} {}", action.emoji, action.label),
                        if action.danger {
                            Style::Danger
                        } else {
                            Style::Secondary
                        },
                    )
                }
            })
            .collect();
        let mut blocks = vec![
            Block::Header {
                text: lines.join("\n"),
                avatar: Some(head(uuid)),
            },
            Block::Divider { big: false },
            Block::Text(ban_line),
            Block::Divider { big: false },
        ];
        blocks.extend(
            buttons
                .chunks(BUTTONS_IN_A_ROW)
                .map(|row| Block::Buttons(row.to_vec())),
        );
        let permission = greys
            .iter()
            .any(|(_, grey)| matches!(grey, Grey::Permission(_)));
        blocks.extend(footnote(&greys).map(|text| {
            if permission {
                let check = Control::CheckAgain(Area::Members);
                Block::Section {
                    text,
                    button: button(panel, check, "Check again", Style::Secondary),
                }
            } else {
                Block::Text(text)
            }
        }));
        let asking = (shown.asks).and_then(|(id, _)| {
            let (request, _) = self.moderation.confirmations.get(&id)?;
            Some((id, request.confirm_label()))
        });
        match (shown.asks, asking) {
            (Some((_, command)), None) => blocks.push(Block::Text(card_line(
                &self.expired_question(Some(command)),
            ))),
            _ => blocks.extend(shown.line.clone().map(Block::Text)),
        }
        if let Some((id, label)) = asking {
            blocks.push(Block::Buttons(vec![
                button(
                    panel,
                    CardControl::Confirm(id).control(),
                    label,
                    Style::Danger,
                ),
                button(
                    panel,
                    CardControl::Cancel(id).control(),
                    "Cancel",
                    Style::Secondary,
                ),
            ]));
        }
        Some(blocks)
    }

    // The card's Back button leads to the member list.
    pub(super) fn card_back(&self, panel: NonZeroU64) -> Option<Control> {
        self.shown_card(panel)
            .map(|_| Control::Page(Area::Members, "back".into()))
    }

    // The card's own controls, or None for a control of the member list.
    pub(super) fn card_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        press: &Press,
        now: Instant,
    ) -> Option<Answer> {
        if action == "back" {
            if let Some(view) = self.panels.view_mut::<MembersView>(panel) {
                view.card = None;
            }
            return Some(Answer::Redraw(vec![]));
        }
        let control = CardControl::parse(action)?;
        let shown = self.shown_card_mut(panel).filter(|shown| match control {
            CardControl::Act(_, id) | CardControl::Run(_, id) => shown.id == id,
            CardControl::Confirm(id) | CardControl::Cancel(id) | CardControl::Check(id) => {
                shown.asks.map(|(asked, _)| asked) == Some(id)
            }
        });
        let Some(shown) = shown else {
            return Some(Answer::Redraw(vec![]));
        };
        shown.user = press.user;
        shown.roles = press.roles.clone();
        let (card, uuid) = (shown.id, shown.uuid);
        let reply = Reply::Card {
            interaction: press.interaction.clone(),
            panel,
            card,
        };
        let asker = Asker::command(press.user, press.name.clone(), press.roles.clone());
        Some(match control {
            CardControl::Act(name, _) => self.card_action_pressed(panel, name, asker, reply, now),
            CardControl::Run(name, _) => {
                match ACTIONS.iter().find(|action| action.definition.name == name) {
                    Some(action) => {
                        let player = self.shown_name(&uuid);
                        let mut arguments = vec![player.plain().to_string()];
                        arguments.extend(press.values.iter().cloned());
                        let command = (action.definition, uuid, arguments);
                        self.run_from_card(panel, command, asker, reply, now)
                    }
                    None => Answer::Redraw(vec![]),
                }
            }
            CardControl::Confirm(id) => match self.moderation.confirmations.get(&id) {
                Some((request, _)) => {
                    let form = CardControl::Check(id).control().id(panel);
                    Answer::Reply(vec![Action::Respond {
                        interaction: press.interaction.clone(),
                        response: check_modal(form, request),
                    }])
                }
                None => Answer::Redraw(vec![]),
            },
            CardControl::Cancel(id) => self.cancel_on_card(panel, id),
            CardControl::Check(id) => {
                let value = press.values.first().map_or("", String::as_str);
                self.check_on_card(panel, id, value, reply, now)
            }
        })
    }

    fn card_action_pressed(
        &mut self,
        panel: NonZeroU64,
        name: &str,
        asker: Asker,
        reply: Reply,
        now: Instant,
    ) -> Answer {
        let Some(action) = ACTIONS.iter().find(|action| action.definition.name == name) else {
            return Answer::Redraw(vec![]);
        };
        let Some(shown) = self.shown_card(panel) else {
            return Answer::Redraw(vec![]);
        };
        let player = self.card_player(shown);
        let card = shown.id;
        let arguments = vec![player.plain().to_string()];
        if action.fields().is_empty() {
            let command = (action.definition, shown.uuid, arguments);
            return self.run_from_card(panel, command, asker, reply, now);
        }
        // A form that the first gate would refuse wastes the member's time.
        if let Err(refused) = self.pass_level(action.definition, asker, &arguments, reply, None) {
            return Answer::Redraw(refused);
        }
        let fields = action
            .fields()
            .iter()
            .zip(&action.definition.arguments[1..])
            .map(|(label, argument)| FormField {
                label: (*label).into(),
                value: String::new(),
                long: false,
                max_length: argument.max_length,
                required: argument.required,
            })
            .collect();
        Answer::Form(PanelResponse::Form {
            id: CardControl::Run(name, card).control().id(panel),
            title: format!("{}: {}", action.label, player.plain()),
            fields,
        })
    }

    fn run_from_card(
        &mut self,
        panel: NonZeroU64,
        (definition, uuid, arguments): (&'static Definition, PlayerUuid, Vec<String>),
        asker: Asker,
        reply: Reply,
        now: Instant,
    ) -> Answer {
        if let Some(shown) = self.shown_card_mut(panel) {
            shown.line = None;
            shown.asks = None;
        }
        let command = ModerationCommand {
            definition,
            arguments,
            player: Some(uuid),
            asker,
            reply,
            names: None,
        };
        Answer::Redraw(self.start_officer_action(command, now))
    }

    // The question of an action from the card, such as a kick's, with its red button and Cancel.
    pub(super) fn card_asks(
        &mut self,
        panel: NonZeroU64,
        card: NonZeroU64,
        id: NonZeroU64,
        command: &'static str,
        question: &Card,
    ) {
        self.card_answered(panel, card, question);
        if let Some(shown) = self.shown_card_mut(panel)
            && shown.id == card
        {
            shown.asks = Some((id, command));
        }
    }

    // Each answer to an action from the card becomes the card's line.
    pub(super) fn card_answered(&mut self, panel: NonZeroU64, card: NonZeroU64, answer: &Card) {
        if let Some(shown) = self.shown_card_mut(panel)
            && shown.id == card
        {
            shown.line = Some(card_line(answer));
        }
    }

    fn cancel_on_card(&mut self, panel: NonZeroU64, id: NonZeroU64) -> Answer {
        let Some((request, _)) = self.moderation.confirmations.remove(&id) else {
            return Answer::Redraw(vec![]);
        };
        if let Some(shown) = self.shown_card_mut(panel) {
            shown.line = Some(card_line(&request.cancelled()));
            shown.asks = None;
        }
        Answer::Redraw(vec![request.audit(CANCELLED, YELLOW)])
    }

    fn check_on_card(
        &mut self,
        panel: NonZeroU64,
        id: NonZeroU64,
        value: &str,
        reply: Reply,
        now: Instant,
    ) -> Answer {
        if !self.moderation.confirmations.contains_key(&id) {
            return Answer::Redraw(vec![]);
        }
        let asks = self.shown_card_mut(panel).and_then(|shown| {
            shown.line = None;
            shown.asks.take()
        });
        let actions = self.check_name(id, value, reply, now);
        // A wrong name keeps the question.
        if self.moderation.confirmations.contains_key(&id)
            && let Some(shown) = self.shown_card_mut(panel)
        {
            shown.asks = asks;
        }
        Answer::Redraw(actions)
    }

    // The permissions that the card's grey buttons need, which its Check again tries again.
    pub(super) fn card_lacks(&self, panel: NonZeroU64) -> Vec<GamePermission> {
        let Some(shown) = self.shown_card(panel) else {
            return vec![];
        };
        let beyond_reach = self.beyond_reach(shown.uuid);
        ACTIONS
            .iter()
            .filter_map(|action| match self.grey(action, shown, beyond_reach) {
                Some(Grey::Permission(permission)) => Some(permission),
                _ => None,
            })
            .collect()
    }
}
