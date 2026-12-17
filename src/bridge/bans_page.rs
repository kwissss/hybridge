use std::num::NonZeroU64;
use std::time::Instant;

use super::bans::Ban;
use super::commands::Level;
use super::embeds::unix;
use super::panel::PanelInput;
use super::panel_pages::{Answer, Area, Control};
use super::panel_view::{Block, SHOWN, Style, button};
use super::{Core, FormField, PanelResponse};

fn ban_line(ban: &Ban) -> String {
    let ends = match ban.until {
        Some(until) => format!("ends <t:{}:R>", unix(until)),
        None => "no end".into(),
    };
    format!(
        "**{}** · {ends}\n-# {} · by <@{}> <t:{}:R>",
        ban.player,
        ban.reason,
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
    pub(super) fn bans_page(&self, panel: NonZeroU64) -> Vec<Block> {
        let mut blocks = vec![
            Block::Text(
                "## 🚫 Bans\nBanned players cannot join the guild. A ban follows the player's UUID, so a new name does not escape it.".into(),
            ),
            Block::Divider { big: false },
        ];
        let bans = self.bans.all();
        if bans.is_empty() {
            blocks.push(Block::Text("No player is banned.".into()));
        }
        blocks.extend(bans.iter().take(SHOWN).map(|ban| Block::Section {
            text: ban_line(ban),
            button: button(
                panel,
                Control::Page(Area::Bans, format!("remove:{}", ban.uuid)),
                "Remove",
                Style::Danger,
            ),
        }));
        if bans.len() > SHOWN {
            let names: Vec<&str> = bans[SHOWN..]
                .iter()
                .map(|ban| ban.player.as_str())
                .collect();
            blocks.push(Block::Text(format!(
                "-# Also banned: {}. Lift these bans with /unban.",
                names.join(", ")
            )));
        }
        blocks.push(Block::Buttons(vec![button(
            panel,
            Control::Page(Area::Bans, "add".into()),
            "Add ban",
            Style::Secondary,
        )]));
        blocks
    }

    pub(super) fn bans_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        input: &PanelInput,
        level: Level,
        now: Instant,
    ) -> Answer {
        if let Some(uuid) = action.strip_prefix("remove:") {
            // A ban that ended or was lifted elsewhere is already gone from the redrawn page.
            return Answer::Redraw(
                match self.bans.all().iter().position(|ban| ban.uuid == uuid) {
                    Some(index) => self.lift_ban(index, input.user),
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
                    field("Duration, such as 30d. Empty for no end", 32, false),
                ],
            }),
            "save" => {
                let started = self.start_ban(
                    &input.values,
                    input.user,
                    input.name.clone(),
                    level < Level::Admin,
                    input.interaction.clone(),
                    now,
                );
                started.map_or_else(Answer::Refusal, Answer::Reply)
            }
            _ => Answer::Redraw(vec![]),
        }
    }
}
