use std::num::NonZeroU64;
use std::time::Instant;

use super::panel::PanelInput;
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, Style, button};
use super::waitlist::waiting;
use super::{Action, Core};

// Discord allows 40 components in a message, and each player in the queue takes 3.
const SHOWN: usize = 8;

impl Core {
    // The queue, which officers and admins see.
    pub(super) fn queue_blocks(&self, panel: NonZeroU64) -> Vec<Block> {
        let queue = self.waitlist.queue();
        let mut text = match self.waitlist_open() {
            true => format!("### ⏳ Waitlist\n{}", waiting(queue.len())),
            false => "### ⏳ Waitlist\nThe waitlist is closed.".into(),
        };
        for offer in self.offer_lines() {
            text.push_str(&format!("\n🎟️ {offer}"));
        }
        let mut blocks = vec![Block::Divider { big: false }, Block::Text(text)];
        blocks.extend(
            queue
                .iter()
                .take(SHOWN)
                .enumerate()
                .map(|(index, &member)| {
                    let player = self
                        .links
                        .of_discord(member)
                        .map_or("no link", |link| link.minecraft.as_str());
                    Block::Section {
                        text: format!(
                            "**{}.** <@{member}> · {}",
                            index + 1,
                            player.replace('_', "\\_")
                        ),
                        button: button(
                            panel,
                            Control::Page(Area::Joining, format!("remove:{member}")),
                            "Remove",
                            Style::Danger,
                        ),
                    }
                }),
        );
        if queue.len() > SHOWN {
            blocks.push(Block::Text(format!("-# And {} more.", queue.len() - SHOWN)));
        }
        blocks
    }

    pub(super) fn joining_control(
        &mut self,
        action: &str,
        input: &PanelInput,
        now: Instant,
    ) -> Vec<Action> {
        match action
            .strip_prefix("remove:")
            .and_then(|member| member.parse().ok())
        {
            Some(member) => self.remove_from_queue(member, input.user, now),
            None => vec![],
        }
    }
}
