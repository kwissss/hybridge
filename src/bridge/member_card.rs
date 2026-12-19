use std::num::NonZeroU64;
use std::time::Instant;

use super::bans::Ban;
use super::cards::{YELLOW, escaped, head, unix};
use super::commands::confirmations::{CANCELLED, EXPIRED, check_modal};
use super::commands::{Definition, ModerationCommand, bans, guild};
use super::components::BUTTONS_IN_A_ROW;
use super::game_permissions::GamePermission;
use super::guild_ranks::GUILD_MASTER;
use super::last_seen::Presence;
use super::officer_actions::{Asker, Reply};
use super::panel::PanelInput;
use super::panel_pages::{Answer, Area, Control};
use super::panel_view::{Block, PanelButton, Style, button};
use super::{Action, Core, FormField, PanelResponse, PlayerUuid, Rank};

// A member card that a panel shows in place of the member list.
pub(super) struct ShownCard {
    // The pick that opened the card, which its controls and the answers to its actions name.
    id: NonZeroU64,
    // None for a pending member, whom the directory could not name yet.
    uuid: Option<PlayerUuid>,
    player: String,
    // The roles of the member who last used the card, which grey its buttons.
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
    // The bridge account's guild permission for the command in the game. None for a ban, which
    // only Hybridge keeps.
    permission: Option<GamePermission>,
    // A form asks for the arguments after the player, with these labels.
    fields: &'static [&'static str],
}

const ACTIONS: [CardAction; 7] = [
    CardAction {
        definition: &guild::PROMOTE,
        label: "Promote",
        emoji: "⬆️",
        danger: false,
        permission: Some(GamePermission::ChangeRanks),
        fields: &[],
    },
    CardAction {
        definition: &guild::DEMOTE,
        label: "Demote",
        emoji: "⬇️",
        danger: false,
        permission: Some(GamePermission::ChangeRanks),
        fields: &[],
    },
    CardAction {
        definition: &guild::SETRANK,
        label: "Set rank",
        emoji: "🎖️",
        danger: false,
        permission: Some(GamePermission::ChangeRanks),
        fields: &["Rank"],
    },
    CardAction {
        definition: &guild::MUTE,
        label: "Mute",
        emoji: "🔇",
        danger: false,
        permission: Some(GamePermission::MuteMembers),
        fields: &["Duration, such as 30m or 2 weeks"],
    },
    CardAction {
        definition: &guild::UNMUTE,
        label: "Unmute",
        emoji: "🔊",
        danger: false,
        permission: Some(GamePermission::MuteMembers),
        fields: &[],
    },
    CardAction {
        definition: &guild::KICK,
        label: "Kick",
        emoji: "👢",
        danger: true,
        permission: Some(GamePermission::Kick),
        fields: &["Reason"],
    },
    CardAction {
        definition: &bans::BAN,
        label: "Ban",
        emoji: "🔨",
        danger: true,
        permission: None,
        fields: &["Reason", "Duration, such as 30d. Empty for forever"],
    },
];

// Why a button of the card is grey, in the order that a button gives its reason.
#[derive(Clone, Copy, PartialEq)]
enum Grey {
    Level,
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
        let plural = if permissions.len() == 1 { "" } else { "s" };
        lines.push(format!(
            "{} {verb} off until the bridge account's rank has the {} permission{plural}.",
            and_list(&labels),
            and_list(&permissions)
        ));
    }
    (!lines.is_empty()).then(|| format!("-# {}", lines.join(" ")))
}

fn and_list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).into(),
        [first, second] => format!("{first} and {second}"),
        [others @ .., last] => format!("{}, and {last}", others.join(", ")),
    }
}

fn ban_text(ban: &Ban) -> String {
    let ends = match ban.until {
        Some(until) => format!("ends <t:{}:R>", unix(until)),
        None => "no end".into(),
    };
    format!(
        "🚫 **Banned**, {ends}\n-# {} · by <@{}>",
        ban.reason, ban.officer
    )
}

impl Core {
    pub(super) fn member_picked(
        &mut self,
        panel: NonZeroU64,
        uuid: Option<PlayerUuid>,
        player: &str,
        input: &PanelInput,
    ) {
        let card = ShownCard {
            id: input.interaction.id,
            uuid,
            player: player.into(),
            roles: input.roles.clone(),
            line: None,
            asks: None,
        };
        self.members.cards.insert(panel, card);
    }

    // The card follows the member's UUID, so a new name shows on it.
    fn card_player(&self, shown: &ShownCard) -> String {
        match &shown.uuid {
            Some(uuid) => self.shown_name(uuid).to_string(),
            None => shown.player.clone(),
        }
    }

    pub(super) fn card_blocks(&self, panel: NonZeroU64) -> Option<Vec<Block>> {
        let shown = self.members.cards.get(&panel)?;
        let uuid = shown.uuid;
        let player = self.card_player(shown);
        let facts = uuid.map(|uuid| self.member_facts(uuid));
        let rank = facts.as_ref().and_then(|facts| facts.rank);
        let mut lines = vec![
            format!("## {}", escaped(&player)),
            format!("Rank **{}**", rank.map_or("not known yet", Rank::as_str)),
        ];
        match facts.as_ref().map(|facts| &facts.presence) {
            Some(Presence::Online) => lines.push("🟢 Online now".into()),
            Some(Presence::Seen(at)) => lines.push(format!("⚫ Seen <t:{}:R>", unix(*at))),
            Some(Presence::NotSeen) | None => {}
        }
        lines.push(match facts.as_ref().and_then(|facts| facts.link) {
            Some(link) => format!("Linked to <@{}>", link.discord),
            None => "Not linked".into(),
        });
        if let Some(notice) = facts.as_ref().and_then(|facts| facts.away) {
            lines.push(format!("Away until <t:{}:f>", unix(notice.until)));
            if !notice.reason.is_empty() {
                lines.push(format!("-# {}", notice.reason));
            }
        }
        let ban_line = match uuid {
            None => "Can't show bans yet, because Hybridge is still looking up this player. \
                     Pick them again in a minute."
                .into(),
            Some(uuid) => self.bans.of(uuid).map_or("Not banned".into(), ban_text),
        };
        let beyond_reach = self.beyond_reach(uuid);
        let mut greys = Vec::new();
        let buttons: Vec<PanelButton> = ACTIONS
            .iter()
            .map(|action| {
                let grey = self.grey(action, &shown.roles, beyond_reach);
                greys.extend(grey.map(|grey| (action, grey)));
                PanelButton {
                    disabled: grey.is_some(),
                    ..button(
                        panel,
                        Control::Page(
                            Area::Members,
                            format!("act:{}:{}", action.definition.name, shown.id),
                        ),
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
                avatar: uuid.map(head),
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
        blocks.extend(footnote(&greys).map(Block::Text));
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
            let control = |verb: &str| Control::Page(Area::Members, format!("{verb}:{id}"));
            blocks.push(Block::Buttons(vec![
                button(panel, control("confirm"), "Confirm", Style::Danger),
                button(panel, control("cancel"), "Cancel", Style::Secondary),
            ]));
        }
        Some(blocks)
    }

    // The card's Back button leads to the member list.
    pub(super) fn card_back(&self, panel: NonZeroU64) -> Option<Control> {
        self.members
            .cards
            .contains_key(&panel)
            .then(|| Control::Page(Area::Members, "back".into()))
    }

    // The card's own controls, or None for a control of the member list.
    pub(super) fn card_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        input: &PanelInput,
        now: Instant,
    ) -> Option<Answer> {
        if action == "back" {
            self.members.cards.remove(&panel);
            return Some(Answer::Redraw(vec![]));
        }
        let (verb, argument) = action.split_once(':')?;
        if !matches!(verb, "act" | "run" | "confirm" | "cancel" | "check") {
            return None;
        }
        // A card that another pick replaced takes no more controls.
        let (name, number) = argument.rsplit_once(':').unwrap_or(("", argument));
        let number = number.parse().ok();
        let shown = self
            .members
            .cards
            .get_mut(&panel)
            .filter(|shown| match verb {
                "act" | "run" => Some(shown.id) == number,
                _ => shown.asks.map(|(id, _)| id) == number,
            });
        let Some(shown) = shown else {
            return Some(Answer::Redraw(vec![]));
        };
        shown.roles = input.roles.clone();
        let card = shown.id;
        let reply = Reply::Card {
            interaction: input.interaction.clone(),
            panel,
            card,
        };
        let asker = Asker::command(input.user, input.name.clone(), input.roles.clone());
        let id = number.expect("the card matched the number");
        Some(match verb {
            "act" => self.card_button_pressed(panel, name, asker, reply, now),
            "run" => match ACTIONS.iter().find(|action| action.definition.name == name) {
                Some(action) => {
                    let player = self.card_player(&self.members.cards[&panel]);
                    let mut arguments = vec![player];
                    arguments.extend(input.values.iter().cloned());
                    self.run_from_card(panel, action.definition, arguments, asker, reply, now)
                }
                None => Answer::Redraw(vec![]),
            },
            "confirm" => match self.moderation.confirmations.get(&id) {
                Some((request, _)) => {
                    let form = Control::Page(Area::Members, format!("check:{id}")).id(panel);
                    Answer::Reply(vec![Action::Respond {
                        interaction: input.interaction.clone(),
                        response: check_modal(form, request),
                    }])
                }
                None => Answer::Redraw(vec![]),
            },
            "cancel" => self.cancel_on_card(panel, id),
            _ => {
                let value = input.values.first().map_or("", String::as_str);
                self.check_on_card(panel, id, value, reply, now)
            }
        })
    }

    fn card_button_pressed(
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
        let shown = &self.members.cards[&panel];
        let player = self.card_player(shown);
        let card = shown.id;
        let arguments = vec![player.clone()];
        if action.fields.is_empty() {
            return self.run_from_card(panel, action.definition, arguments, asker, reply, now);
        }
        // A form that the first gate would refuse wastes the member's time.
        if let Err(mut refused) = self.pass_level(action.definition, asker, &arguments, reply, None)
        {
            self.show_on_cards(&mut refused);
            return Answer::Redraw(refused);
        }
        let fields = action
            .fields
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
        let form = format!("run:{name}:{card}");
        Answer::Form(PanelResponse::Form {
            id: Control::Page(Area::Members, form).id(panel),
            title: format!("{}: {player}", action.label),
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
        if let Some(shown) = self.members.cards.get_mut(&panel) {
            shown.line = None;
            shown.asks = None;
        }
        let command = ModerationCommand {
            definition,
            arguments,
            asker,
            reply,
        };
        let mut actions = self.start_officer_action(command, now);
        self.show_on_cards(&mut actions);
        Answer::Redraw(actions)
    }

    // The question of an action from the card, such as a kick's, with Confirm and Cancel.
    pub(super) fn card_asks(
        &mut self,
        panel: NonZeroU64,
        card: NonZeroU64,
        id: NonZeroU64,
        title: &'static str,
        question: &str,
    ) {
        if let Some(shown) = self.members.cards.get_mut(&panel)
            && shown.id == card
        {
            shown.line = Some(format!("**{title}** · {question}"));
            shown.asks = Some((id, title));
        }
    }

    fn cancel_on_card(&mut self, panel: NonZeroU64, id: NonZeroU64) -> Answer {
        let shown = self.members.cards.get_mut(&panel);
        let (shown, Some((request, _))) = (shown, self.moderation.confirmations.remove(&id)) else {
            return Answer::Redraw(vec![]);
        };
        if let Some(shown) = shown {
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
        let asks = self.members.cards.get_mut(&panel).and_then(|shown| {
            shown.line = None;
            shown.asks.take()
        });
        let mut actions = self.check_name(id, value, reply, now);
        // A wrong name keeps the question.
        if self.moderation.confirmations.contains_key(&id)
            && let Some(shown) = self.members.cards.get_mut(&panel)
        {
            shown.asks = asks;
        }
        self.show_on_cards(&mut actions);
        Answer::Redraw(actions)
    }

    // Each answer to an action from a card becomes the card's line.
    pub(super) fn show_on_cards(&mut self, actions: &mut Vec<Action>) {
        actions.retain(|action| {
            let Action::ShowOnCard {
                panel,
                card,
                answer,
            } = action
            else {
                return true;
            };
            if let Some(shown) = self.members.cards.get_mut(panel)
                && shown.id == *card
            {
                shown.line = Some(answer.sections.join("\n").replacen('\n', " · ", 1));
            }
            false
        });
    }

    // The card keeps to the roles, so Manage Server, which opens the panel, counts for nothing.
    fn grey(&self, action: &CardAction, roles: &[NonZeroU64], beyond_reach: bool) -> Option<Grey> {
        if self.level_for(roles, action.definition) < action.definition.level {
            return Some(Grey::Level);
        }
        let permission = action.permission?;
        if beyond_reach {
            return Some(Grey::Rank);
        }
        (!self.may_in_game(permission)).then_some(Grey::Permission(permission))
    }

    // Hypixel acts on no member at or above the bridge account's rank, and on no Guild Master.
    // A member or a bridge account of an unknown rank is in reach until the gates find out.
    fn beyond_reach(&self, uuid: Option<PlayerUuid>) -> bool {
        let Some(uuid) = uuid else {
            return false;
        };
        let Some(place) = self.member_place(uuid) else {
            return false;
        };
        let reach = self.rank_reach();
        reach.account().is_some() && !reach.reaches(place)
            || self.listed_rank(uuid) == Some(&GUILD_MASTER.into())
    }
}
