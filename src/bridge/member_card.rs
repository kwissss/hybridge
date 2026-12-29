use std::num::NonZeroU64;
use std::time::Instant;

use super::answer_style::and_list;
use super::bans::Ban;
use super::cards::{YELLOW, head, unix};
use super::commands::confirmations::{CANCELLED, EXPIRED, check_modal};
use super::commands::{
    Definition, ModerationCommand, Run, ban, demote, kick, mute, promote, set_rank, unmute,
};
use super::components::BUTTONS_IN_A_ROW;
use super::disabled::{WHO_GRANTS_IT, WHO_GRANTS_THEM};
use super::discord_text::OutsideText;
use super::game_permissions::GamePermission;
use super::guild_ranks::GUILD_MASTER;
use super::last_seen::Presence;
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
    user: NonZeroU64,
    roles: Vec<NonZeroU64>,
    // The answer to the last action from the card.
    line: Option<String>,
    // The confirmation that the card asks for, and the title of its action.
    asks: Option<(NonZeroU64, &'static str)>,
}

// A button of the member card, which runs the command of the same name.
struct CardAction {
    definition: &'static Definition,
    label: &'static str,
    emoji: &'static str,
    danger: bool,
}

impl CardAction {
    // The bridge account's guild permission for the command in the game. None for a ban, which
    // only Hybridge keeps.
    fn permission(&self) -> Option<GamePermission> {
        match &self.definition.run {
            Run::Guild(guild) => guild.permission,
            _ => None,
        }
    }

    // A form asks for the arguments after the player, with these labels.
    fn fields(&self) -> &'static [&'static str] {
        match &self.definition.run {
            Run::Guild(guild) => guild.second.labels(),
            // A ban, the one button that runs no guild command.
            _ => &["Reason", "Duration, such as 30d. Empty for forever"],
        }
    }
}

const ACTIONS: [CardAction; 7] = [
    CardAction {
        definition: &promote::PROMOTE,
        label: "Promote",
        emoji: "⬆️",
        danger: false,
    },
    CardAction {
        definition: &demote::DEMOTE,
        label: "Demote",
        emoji: "⬇️",
        danger: false,
    },
    CardAction {
        definition: &set_rank::SETRANK,
        label: "Set rank",
        emoji: "🎖️",
        danger: false,
    },
    CardAction {
        definition: &mute::MUTE,
        label: "Mute",
        emoji: "🔇",
        danger: false,
    },
    CardAction {
        definition: &unmute::UNMUTE,
        label: "Unmute",
        emoji: "🔊",
        danger: false,
    },
    CardAction {
        definition: &kick::KICK,
        label: "Kick",
        emoji: "👢",
        danger: true,
    },
    CardAction {
        definition: &ban::BAN,
        label: "Ban",
        emoji: "🔨",
        danger: true,
    },
];

// Why a button of the card is grey, in the order that a button gives its reason.
#[derive(Clone, Copy, PartialEq)]
enum Grey {
    Level,
    TurnedOff,
    BridgeAccount,
    Rank,
    Permission(GamePermission),
}

// The line under the buttons, with each reason once.
fn footnote(greys: &[(&CardAction, Grey)]) -> Option<String> {
    let mut lines = Vec::new();
    let has = |reason| greys.iter().any(|&(_, grey)| grey == reason);
    if has(Grey::Level) {
        lines.push("You need an officer role for the grey buttons.".to_string());
    }
    if has(Grey::TurnedOff) {
        lines.push("Your roles can't use the grey buttons.".into());
    }
    if has(Grey::BridgeAccount) {
        let text = "This is the bridge account, so the grey buttons don't work on it.";
        lines.push(text.into());
    }
    if has(Grey::Rank) {
        lines.push("Their rank is too high for the bridge account.".into());
    }
    let mut labels = Vec::new();
    let mut permissions = Vec::new();
    for &(action, grey) in greys {
        if let Grey::Permission(permission) = grey {
            labels.push(action.label);
            if !permissions.contains(&permission.name()) {
                permissions.push(permission.name());
            }
        }
    }
    if !labels.is_empty() {
        let verb = if labels.len() == 1 { "is" } else { "are" };
        let hint = if permissions.len() == 1 {
            WHO_GRANTS_IT
        } else {
            WHO_GRANTS_THEM
        };
        lines.push(format!(
            "{} {verb} off until the bridge account's rank has {}. {hint}",
            and_list(&labels),
            and_list(&permissions)
        ));
    }
    (!lines.is_empty()).then(|| format!("-# {}", lines.join(" ")))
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
        let asking = shown
            .asks
            .filter(|(id, _)| self.moderation.confirmations.contains_key(id));
        match (shown.asks, asking) {
            (Some((_, title)), None) => {
                blocks.push(Block::Text(format!("**{title}** · {EXPIRED}")))
            }
            _ => blocks.extend(shown.line.clone().map(Block::Text)),
        }
        if let Some((id, _)) = asking {
            blocks.push(Block::Buttons(vec![
                button(
                    panel,
                    CardControl::Confirm(id).control(),
                    "Confirm",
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
                        self.run_from_card(panel, action.definition, arguments, asker, reply, now)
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
            return self.run_from_card(panel, action.definition, arguments, asker, reply, now);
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
        definition: &'static Definition,
        arguments: Vec<String>,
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
            asker,
            reply,
        };
        Answer::Redraw(self.start_officer_action(command, now))
    }

    // The question of an action from the card, such as a kick's, with Confirm and Cancel.
    pub(super) fn card_asks(
        &mut self,
        panel: NonZeroU64,
        card: NonZeroU64,
        id: NonZeroU64,
        title: &'static str,
        question: &Card,
    ) {
        self.card_answered(panel, card, question);
        if let Some(shown) = self.shown_card_mut(panel)
            && shown.id == card
        {
            shown.asks = Some((id, title));
        }
    }

    // Each answer to an action from the card becomes the card's line.
    pub(super) fn card_answered(&mut self, panel: NonZeroU64, card: NonZeroU64, answer: &Card) {
        if let Some(shown) = self.shown_card_mut(panel)
            && shown.id == card
        {
            shown.line = Some(answer.sections.join("\n").replacen('\n', " · ", 1));
        }
    }

    fn cancel_on_card(&mut self, panel: NonZeroU64, id: NonZeroU64) -> Answer {
        let Some((request, _)) = self.moderation.confirmations.remove(&id) else {
            return Answer::Redraw(vec![]);
        };
        if let Some(shown) = self.shown_card_mut(panel) {
            shown.line = Some(format!("**{}** · Cancelled.", request.definition.title));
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

    // The card keeps to the admin users and the roles, so Manage Server, which opens the panel, counts for nothing.
    fn grey(
        &self,
        action: &CardAction,
        &ShownCard {
            user, ref roles, ..
        }: &ShownCard,
        beyond_reach: Option<Grey>,
    ) -> Option<Grey> {
        if self.level_for(user, roles, action.definition) < action.definition.level {
            return Some(if self.level_of(user, roles) < action.definition.level {
                Grey::Level
            } else {
                Grey::TurnedOff
            });
        }
        if beyond_reach == Some(Grey::BridgeAccount) {
            return beyond_reach;
        }
        let permission = action.permission()?;
        if beyond_reach.is_some() {
            return beyond_reach;
        }
        (!self.may_in_game(permission)).then_some(Grey::Permission(permission))
    }

    // Hypixel acts on no member at or above the bridge account's rank, and on no Guild Master.
    // A member or a bridge account of an unknown rank is in reach until the gates find out.
    fn beyond_reach(&self, uuid: PlayerUuid) -> Option<Grey> {
        if self.bridge_account.is(uuid) {
            return Some(Grey::BridgeAccount);
        }
        let place = self.member_place(uuid)?;
        let reach = self.rank_reach();
        let too_high = reach.account().is_some() && !reach.reaches(place)
            || self.listed_rank(uuid) == Some(&GUILD_MASTER.into());
        too_high.then_some(Grey::Rank)
    }
}
