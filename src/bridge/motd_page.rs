use std::num::NonZeroU64;
use std::time::Instant;

use super::Press;
use super::commands::Level;
use super::connection::NOT_CONNECTED;
use super::disabled::Feature;
use super::discord_text::OutsideText;
use super::motd::{MAX_LINES, Purpose, numbered};
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};
use super::{Core, FormField, Mark, MotdSchedule, PanelButton, PanelResponse};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |_, _| "MOTD\nThe guild's message of the day".into(),
        button: "Edit",
    }),
    opened: |core, _| {
        core.motd_opened();
        Vec::new()
    },
    control: |core, pressed| {
        core.motd_control(pressed.panel, pressed.action, pressed.press, pressed.now)
    },
    ..Page::new(
        "motd",
        Level::Officer,
        Mark::PageMotd,
        Blocks::Own(|core, panel, _| core.motd_page(panel).into()),
    )
};

#[derive(Default)]
pub(super) struct MotdView {
    // The lines that the open form started from.
    form: Option<Vec<String>>,
    // The state of the latest save, under the page.
    note: Option<String>,
    // The schedule that the page shows for the officer to confirm.
    pub(super) draft: Option<MotdSchedule>,
}

impl Core {
    pub(super) fn motd_opened(&mut self) {
        self.motd.lines = None;
        self.read_motd();
    }

    pub(super) fn motd_note(&mut self, panel: NonZeroU64, note: Option<String>) {
        if let Some(view) = self.panels.view_mut::<MotdView>(panel) {
            view.note = note;
        }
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
        let note = self
            .panels
            .view::<MotdView>(panel)
            .and_then(|view| view.note.as_ref());
        if let Some(note) = note {
            blocks.push(Block::Text(note.clone()));
        }
        blocks
    }

    pub(super) fn motd_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        press: &Press,
        now: Instant,
    ) -> Answer {
        let refuse = |text: &str| Answer::Refusal(text.into());
        if let Some(text) = self.guild_refusal()
            && !["discard", "cancel"].contains(&action)
        {
            return refuse(text);
        }
        match action {
            "edit" => {
                let Some(Ok(lines)) = &self.motd.lines else {
                    return refuse("Wait until the page shows the MOTD.");
                };
                let value = lines.join("\n");
                let Some(view) = self.panels.view_mut::<MotdView>(panel) else {
                    return Answer::Redraw(vec![]);
                };
                view.form = Some(lines.clone());
                Answer::Form(PanelResponse::Form {
                    id: Control::Page(Area::Motd, "save".into()).id(panel),
                    title: "MOTD".into(),
                    fields: vec![FormField {
                        label: format!("One line each, at most {MAX_LINES} lines"),
                        value,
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
                let form = self.panels.view_mut::<MotdView>(panel);
                let Some(before) = form.and_then(|view| view.form.take()) else {
                    return refuse("This form is out of date. Open it again.");
                };
                let text = press.values.first().map(String::as_str).unwrap_or_default();
                let wanted = match self.form_lines(text) {
                    Ok(wanted) => wanted,
                    Err(text) => return Answer::Refusal(text),
                };
                if wanted == before {
                    self.motd_note(panel, Some("-# The MOTD didn't change.".into()));
                    return Answer::Redraw(vec![]);
                }
                let note = "-# Checking the MOTD in the game before the save…";
                self.motd_note(panel, Some(note.into()));
                self.write_motd(Purpose::Form(panel), press.user, Some(before), wanted);
                Answer::Redraw(vec![])
            }
            _ => self.schedule_control(panel, action, press, now),
        }
    }
}
