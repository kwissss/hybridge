use std::num::NonZeroU64;
use std::time::Instant;

use super::Press;
use super::answer_style::plural;
use super::bans::Ban;
use super::cards::unix;
use super::commands::bans::UNBAN;
use super::commands::{Level, failure_card};
use super::components::{List, Parts};
use super::discord_text::OutsideText;
use super::officer_actions::Asker;
use super::officer_replies::Reply;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};
use super::{Action, Core, FormField, Mark, PanelResponse, PlayerUuid, Response};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            let banned = match core.bans.all().len() {
                0 => "No player is banned".into(),
                count => plural(count as u64, "banned player"),
            };
            format!("### {} Bans\n{banned}", core.mark(Mark::PageBans))
        },
        button: "Edit",
    }),
    opened: |core, _, now| core.name_banned(now),
    control: |core, pressed| {
        core.bans_control(pressed.panel, pressed.action, pressed.press, pressed.now)
    },
    ..Page::new(
        "bans",
        Level::Officer,
        Blocks::Own(|core, panel, _| core.bans_page(panel)),
    )
};

fn ban_line(ban: &Ban, player: &str) -> String {
    let ends = match ban.until {
        Some(until) => format!("ends <t:{}:R>", unix(until)),
        None => "no end".into(),
    };
    format!(
        "**{player}** · {ends}\n-# {} · by <@{}> <t:{}:R>",
        OutsideText::from(&ban.reason),
        ban.officer,
        unix(ban.at)
    )
}

fn field(label: &str, max_length: u16, required: bool) -> FormField {
    FormField {
        label: label.into(),
        value: String::new(),
        long: false,
        max_length,
        required,
    }
}

impl Core {
    // A ban whose player the directory cannot name shows the UUID until the answer redraws it.
    fn name_banned(&mut self, now: Instant) -> Vec<Action> {
        let uuids: Vec<PlayerUuid> = self.bans.all().iter().map(|ban| ban.uuid).collect();
        uuids
            .into_iter()
            .flat_map(|uuid| self.find_name(uuid, now))
            .collect()
    }

    fn bans_page(&self, panel: NonZeroU64) -> Parts<'_> {
        let mut parts = Parts::from(vec![
            Block::Text(
                "## Bans\nBanned players can't join the guild, even with a new name.".into(),
            ),
            Block::Divider { big: false },
        ]);
        let bans = self.bans.all();
        if bans.is_empty() {
            parts.push(Block::Text("No player is banned.".into()));
        }
        let rows = bans
            .iter()
            .map(|ban| Block::Section {
                text: ban_line(ban, &self.shown_name(&ban.uuid).to_string()),
                button: button(
                    panel,
                    Control::Page(Area::Bans, format!("remove:{}", ban.uuid)),
                    "Remove",
                    Style::Danger,
                ),
            })
            .collect();
        parts.list(List::new(rows, move |shown| {
            let names: Vec<String> = bans[shown..]
                .iter()
                .map(|ban| self.shown_name(&ban.uuid).to_string())
                .collect();
            format!(
                "-# Also banned: {}. Use /unban to lift these.",
                names.join(", ")
            )
        }));
        parts.push(Block::Section {
            text: "**Add ban**\nAsks for the player, a reason, and how long.".into(),
            button: button(
                panel,
                Control::Page(Area::Bans, "add".into()),
                "Add",
                Style::Secondary,
            ),
        });
        parts
    }

    fn bans_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        press: &Press,
        now: Instant,
    ) -> Answer {
        if let Some(uuid) = action.strip_prefix("remove:") {
            if !press.manager && self.level_for(&press.roles, &UNBAN) < UNBAN.level {
                let text = self.level_text(&press.roles, &UNBAN);
                return Answer::Reply(vec![Action::Respond {
                    interaction: press.interaction.clone(),
                    response: Response::PrivateCard(failure_card("Not allowed", &text)),
                }]);
            }
            let uuid = PlayerUuid::parse(uuid);
            // A ban that ended or was lifted elsewhere is already gone from the redrawn page.
            return Answer::Redraw(
                match self
                    .bans
                    .all()
                    .iter()
                    .position(|ban| Some(ban.uuid) == uuid)
                {
                    Some(index) => self.lift_ban(index, press.user),
                    None => vec![],
                },
            );
        }
        match action {
            "add" => Answer::Form(PanelResponse::Form {
                id: Control::Page(Area::Bans, "save".into()).id(panel),
                title: "Ban a player".into(),
                fields: vec![
                    field("Player", 16, true),
                    field("Reason", 100, true),
                    field("Duration, such as 30d. Empty for forever", 32, false),
                ],
            }),
            "save" => {
                let asker = Asker::on_panel(press);
                let reply = Reply::New(press.interaction.clone());
                let started = self.start_ban(&press.values, asker, reply, now);
                started.map_or_else(Answer::Refusal, Answer::Reply)
            }
            _ => Answer::Redraw(vec![]),
        }
    }
}
