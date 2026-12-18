use std::num::NonZeroU64;
use std::time::Instant;

use super::answer_style::plural;
use super::bans::Ban;
use super::commands::Level;
use super::components::sections;
use super::embeds::unix;
use super::officer_actions::Officer;
use super::panel::PanelInput;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};
use super::{Action, Core, FormField, PanelResponse};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core| match core.bans.all().len() {
            0 => "### 🚫 Bans\nNo player is banned".into(),
            count => format!("### 🚫 Bans\n{}", plural(count as u64, "banned player")),
        },
        button: "Edit",
    }),
    opened: |core, _, now| core.name_banned(now),
    control: |core, click| {
        core.bans_control(
            click.panel,
            click.action,
            click.input,
            click.level,
            click.now,
        )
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
    // A ban whose player the directory cannot name shows the UUID until the answer redraws it.
    fn name_banned(&mut self, now: Instant) -> Vec<Action> {
        let uuids: Vec<String> = self.bans.all().iter().map(|ban| ban.uuid.clone()).collect();
        uuids
            .iter()
            .flat_map(|uuid| self.find_name(uuid, now))
            .collect()
    }

    fn bans_page(&self, panel: NonZeroU64) -> Vec<Block> {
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
        blocks.extend(sections(
            bans,
            |_, ban| Block::Section {
                text: ban_line(ban, self.shown_name(&ban.uuid)),
                button: button(
                    panel,
                    Control::Page(Area::Bans, format!("remove:{}", ban.uuid)),
                    "Remove",
                    Style::Danger,
                ),
            },
            |rest| {
                let names: Vec<&str> = rest.iter().map(|ban| self.shown_name(&ban.uuid)).collect();
                format!(
                    "-# Also banned: {}. Lift these bans with /unban.",
                    names.join(", ")
                )
            },
        ));
        blocks.push(Block::Buttons(vec![button(
            panel,
            Control::Page(Area::Bans, "add".into()),
            "Add ban",
            Style::Secondary,
        )]));
        blocks
    }

    fn bans_control(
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
                let officer = Officer {
                    id: input.user,
                    name: input.name.clone(),
                    level,
                    roles: input.roles.clone(),
                };
                let started =
                    self.start_ban(&input.values, officer, input.interaction.clone(), now);
                started.map_or_else(Answer::Refusal, Answer::Reply)
            }
            _ => Answer::Redraw(vec![]),
        }
    }
}
