use std::num::NonZeroU64;
use std::time::Instant;

use super::Press;
use super::commands::Level;
use super::components::{List, Parts};
use super::disabled::notice;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};
use super::setting::Key;
use super::waitlist::waiting;
use super::{Action, Core, Mark};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "Joining\nAuto-accept {} · Welcome {}",
                core.shown(Key::AutoAccept),
                core.shown(Key::Welcome)
            )
        },
        button: "Edit",
    }),
    control: |core, pressed| {
        Answer::Redraw(core.joining_control(pressed.action, pressed.press, pressed.now))
    },
    ..Page::new(
        "joining",
        Level::Officer,
        Mark::PageJoining,
        Blocks::Own(Core::joining_page),
    )
};

impl Core {
    // Officers see the queue, and only admins see the settings.
    fn joining_page(&self, panel: NonZeroU64, level: Level) -> Parts<'_> {
        let mut parts = Parts::from(vec![Block::Text("## Joining".into())]);
        if level == Level::Admin {
            parts.push(Block::Divider { big: false });
            parts.settings(self.setting_fields(panel, Area::Joining));
        }
        if self.waitlist_open() {
            self.queue(panel, &mut parts);
        }
        parts
    }

    // No disabled feature, because the waitlist runs without the check.
    pub(super) fn unchecked_levels(&self) -> Option<String> {
        let unchecked =
            self.waitlist_open() && self.settings.min_level() > 0 && !self.settings.lookups();
        unchecked.then(|| {
            notice(
                &self.mark(Mark::Warning),
                "The waitlist doesn't check SkyBlock levels",
                "until Hybridge has a Hypixel API key.",
            )
        })
    }

    fn queue(&self, panel: NonZeroU64, parts: &mut Parts) {
        let queue = self.queued_members();
        let mut text = format!("### Waitlist\n{}", waiting(queue.len()));
        if let Some(line) = self.unchecked_levels() {
            text.push_str(&format!("\n{}", parts.mark_problem_and_quote(&line)));
        }
        for offer in self.offer_lines() {
            text.push_str(&format!("\n🎟️ {offer}"));
        }
        parts.extend([Block::Divider { big: false }, Block::Text(text)]);
        let rows = queue
            .iter()
            .enumerate()
            .map(|(index, &member)| {
                let player = self
                    .links
                    .of_discord(member)
                    .map_or("no link".into(), |link| self.link_name(link).to_string());
                Block::Section {
                    text: format!("**{}.** <@{member}> · {player}", index + 1),
                    button: button(
                        panel,
                        Control::Page(Area::Joining, format!("remove:{member}")),
                        "Remove",
                        Style::Danger,
                    ),
                }
            })
            .collect();
        let total = queue.len();
        parts.list(List::new(rows, move |shown| {
            format!("-# And {} more.", total - shown)
        }));
    }

    fn joining_control(&mut self, action: &str, press: &Press, now: Instant) -> Vec<Action> {
        match action
            .strip_prefix("remove:")
            .and_then(|member| member.parse().ok())
        {
            Some(member) => self.remove_from_queue(member, press.user, now),
            None => vec![],
        }
    }
}
