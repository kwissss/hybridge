use std::num::NonZeroU64;
use std::time::Instant;

use super::commands::Level;
use super::components::sections;
use super::embeds::escaped;
use super::panel::PanelInput;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};
use super::setting::Key;
use super::waitlist::waiting;
use super::{Action, Core};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core| {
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
        let mut blocks = vec![Block::Text(
            "## 🚪 Joining\nHow players get into the guild without an officer.".into(),
        )];
        // Officers see the queue, and only admins see the settings.
        if level == Level::Admin {
            blocks.push(Block::Divider { big: false });
            blocks.extend(self.setting_fields(panel, Area::Joining));
        }
        blocks.extend(self.queue_blocks(panel));
        blocks
    }

    fn queue_blocks(&self, panel: NonZeroU64) -> Vec<Block> {
        let queue = &self.waitlist.queue;
        let mut text = match self.waitlist_open() {
            true => format!("### ⏳ Waitlist\n{}", waiting(queue.len())),
            false => "### ⏳ Waitlist\nThe waitlist is closed.".into(),
        };
        for offer in self.offer_lines() {
            text.push_str(&format!("\n🎟️ {offer}"));
        }
        let mut blocks = vec![Block::Divider { big: false }, Block::Text(text)];
        blocks.extend(sections(
            queue,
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
