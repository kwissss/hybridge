use std::num::NonZeroU64;
use std::time::Instant;

use super::cards::escaped;
use super::commands::Level;
use super::components::{SECTIONS, sections};
use super::disabled::Feature;
use super::panel::PanelInput;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};
use super::setting::Key;
use super::waitlist::waiting;
use super::{Action, Core};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### 🚪 Joining\nAuto-accept {} · Welcome {}",
                core.shown(Key::AutoAccept),
                core.shown(Key::Welcome)
            )
        },
        button: "Edit",
    }),
    control: |core, click| {
        Answer::Redraw(core.joining_control(click.action, click.input, click.now))
    },
    ..Page::new("joining", Level::Officer, Blocks::Own(Core::joining_page))
};

impl Core {
    fn joining_page(&self, panel: NonZeroU64, level: Level) -> Vec<Block> {
        let mut blocks = vec![Block::Text("## Joining".into())];
        // Officers see the queue, and only admins see the settings, which take the room of 5
        // sections in Discord's 40 components.
        let mut shown = SECTIONS;
        let off = self
            .disabled()
            .into_iter()
            .find(|disabled| disabled.feature == Feature::Waitlist)
            .map(|disabled| disabled.line);
        if level == Level::Admin {
            blocks.push(Block::Divider { big: false });
            for key in Area::Joining.keys() {
                match key {
                    Key::WelcomeTemplate if !self.settings.welcome() => {}
                    Key::WaitlistChannel => blocks.extend(self.waitlist_field(panel, off.clone())),
                    _ => blocks.extend(self.setting_field(panel, key)),
                }
            }
            shown -= 5;
        } else if let Some(line) = off {
            blocks.extend([Block::Divider { big: false }, Block::Text(line)]);
        }
        if self.waitlist_open() {
            blocks.extend(self.queue_blocks(panel, shown));
        }
        blocks
    }

    // The waitlist's channel menu, with a warning under it while the bot can't post there.
    fn waitlist_field(&self, panel: NonZeroU64, off: Option<String>) -> Vec<Block> {
        let mut blocks = self.setting_field(panel, Key::WaitlistChannel);
        if let Some(line) = off {
            if let Some(Block::Text(title)) = blocks.first_mut() {
                *title = title.replacen("**", "**⚠️ ", 1);
            }
            blocks.push(Block::Text(line));
        }
        blocks
    }

    fn queue_blocks(&self, panel: NonZeroU64, shown: usize) -> Vec<Block> {
        let queue = &self.waitlist.queue;
        let mut text = format!("### Waitlist\n{}", waiting(queue.len()));
        for offer in self.offer_lines() {
            text.push_str(&format!("\n🎟️ {offer}"));
        }
        let mut blocks = vec![Block::Divider { big: false }, Block::Text(text)];
        blocks.extend(sections(
            queue,
            shown,
            |index, &member| {
                let player = self
                    .links
                    .of_discord(member)
                    .map_or("no link", |link| self.link_name(link));
                Block::Section {
                    text: format!("**{}.** <@{member}> · {}", index + 1, escaped(player)),
                    button: button(
                        panel,
                        Control::Page(Area::Joining, format!("remove:{member}")),
                        "Remove",
                        Style::Danger,
                    ),
                }
            },
            |rest| format!("-# And {} more.", rest.len()),
        ));
        blocks
    }

    fn joining_control(&mut self, action: &str, input: &PanelInput, now: Instant) -> Vec<Action> {
        match action
            .strip_prefix("remove:")
            .and_then(|member| member.parse().ok())
        {
            Some(member) => self.remove_from_queue(member, input.user, now),
            None => vec![],
        }
    }
}
