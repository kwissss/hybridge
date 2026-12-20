use std::num::NonZeroU64;
use std::time::Instant;

use super::commands::Level;
use super::connection::NOT_CONNECTED;
use super::disabled::Feature;
use super::discord_text::OutsideText;
use super::motd::{MAX_LINES, Purpose, numbered};
use super::panel::PanelInput;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};
use super::{Core, FormField, PanelButton, PanelResponse};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |_, _| "### 📝 MOTD\nThe guild's message of the day".into(),
        button: "Edit",
    }),
    opened: |core, panel, _| {
        core.motd_opened(panel);
        Vec::new()
    },
    control: |core, click| core.motd_control(click.panel, click.action, click.input, click.now),
    closed: |core, panel| core.motd_closed(panel),
    ..Page::new(
        "motd",
        Level::Officer,
        Blocks::Own(|core, panel, _| core.motd_page(panel).into()),
    )
};

impl Core {
    pub(super) fn motd_opened(&mut self, panel: NonZeroU64) {
        self.motd.lines = None;
        self.motd.notes.remove(&panel);
        self.read_motd();
    }

    pub(super) fn motd_closed(&mut self, panel: NonZeroU64) {
        self.motd.forms.remove(&panel);
        self.motd.notes.remove(&panel);
        self.motd.drafts.remove(&panel);
    }

    pub(super) fn motd_page(&self, panel: NonZeroU64) -> Vec<Block> {
        let mut blocks = vec![
            Block::Text("## MOTD\nThe guild's message of the day.".into()),
            Block::Divider { big: false },
        ];
        match &self.motd.lines {
            None if self.connections.minecraft() => {
                blocks.push(Block::Text("-# Reading the MOTD from Hypixel…".into()));
            }
            None => blocks.push(Block::Text(
                "-# The MOTD shows once the bridge connects to Hypixel.".into(),
            )),
            Some(Err(reply)) => {
                blocks.push(Block::Text(format!(
                    "Hypixel didn't list the MOTD: {}",
                    OutsideText::from(reply)
                )));
            }
            Some(Ok(lines)) => {
                let (text, name, label) = if lines.is_empty() {
                    ("The guild has no MOTD yet.".into(), "Set MOTD", "Set")
                } else {
                    (numbered(lines), "Edit MOTD", "Edit")
                };
                blocks.push(Block::Text(text));
                blocks.push(Block::Section {
                    text: format!("**{name}**\nChanges the guild's MOTD now."),
                    button: PanelButton {
                        disabled: !self.can_run(Feature::MotdChanges),
                        ..button(
                            panel,
                            Control::Page(Area::Motd, "edit".into()),
                            label,
                            Style::Secondary,
                        )
                    },
                });
            }
        }
        blocks.extend(self.schedule_blocks(panel));
        if let Some(note) = self.motd.notes.get(&panel) {
            blocks.push(Block::Text(note.clone()));
        }
        blocks
    }

    pub(super) fn motd_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        input: &PanelInput,
        now: Instant,
    ) -> Answer {
        let refuse = |text: &str| Answer::Refusal(text.into());
        match action {
            "edit" => {
                let Some(Ok(lines)) = &self.motd.lines else {
                    return refuse("Wait until the page shows the MOTD.");
                };
                self.motd.forms.insert(panel, lines.clone());
                Answer::Form(PanelResponse::Form {
                    id: Control::Page(Area::Motd, "save".into()).id(panel),
                    title: "MOTD".into(),
                    fields: vec![FormField {
                        label: format!("One line each, at most {MAX_LINES} lines"),
                        value: lines.join("\n"),
                        long: true,
                        max_length: 4000,
                        required: false,
                    }],
                })
            }
            "save" => {
                if !self.connections.minecraft() {
                    return refuse(NOT_CONNECTED);
                }
                if self.motd_saving() {
                    return refuse("Another MOTD change is saving. Try again in a moment.");
                }
                let Some(before) = self.motd.forms.remove(&panel) else {
                    return refuse("This form is out of date. Open it again.");
                };
                let text = input.values.first().map(String::as_str).unwrap_or_default();
                let wanted = match self.form_lines(text) {
                    Ok(wanted) => wanted,
                    Err(text) => return Answer::Refusal(text),
                };
                if wanted == before {
                    self.motd
                        .notes
                        .insert(panel, "-# The MOTD didn't change.".into());
                    return Answer::Redraw(vec![]);
                }
                self.motd.notes.insert(
                    panel,
                    "-# Checking the MOTD in the game before the save…".into(),
                );
                self.write_motd(Purpose::Form(panel), input.user, Some(before), wanted);
                Answer::Redraw(vec![])
            }
            _ => self.schedule_control(panel, action, input, now),
        }
    }
}
