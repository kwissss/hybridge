use std::num::NonZeroU64;
use std::time::Instant;

use crate::bridge::commands::skyblock::and_list;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::panel_pages::Area;
use crate::bridge::panel_view::{Block, Style};
use crate::bridge::{Action, Core, PlayerUuid, Press};

use super::Competition;
use super::page::competitions_button;
use super::planning::what;

const NAMED: usize = 10;

impl Core {
    // What the page shows in place of the days while an admin changes the players.
    pub(super) fn players_blocks(
        &self,
        panel: NonZeroU64,
        competition: &Competition,
    ) -> [Block; 2] {
        let id = competition.id;
        let name = OutsideText::from(&competition.name);
        let removed = &competition.removed_players;
        let mut text = format!(
            "**{name}** has {}.\nA removed player is off the standings and can't sign up again.",
            match competition.sign_ups.len() {
                1 => "1 player".into(),
                count => format!("{count} players"),
            }
        );
        if !removed.is_empty() {
            let mut names: Vec<String> = (removed.iter().take(NAMED))
                .map(|uuid| self.shown_name(uuid).to_string())
                .collect();
            if removed.len() > NAMED {
                names.push(format!("{} more", removed.len() - NAMED));
            }
            text.push_str(&format!("\n-# Removed: {}", and_list(&names)));
        }
        let button = |action: &str, label: &str, style: Style| {
            competitions_button(panel, action, label, style)
        };
        let mut buttons = Vec::new();
        if !competition.sign_ups.is_empty() {
            buttons.push(button(
                &format!("remove:{id}"),
                "Remove a player",
                Style::Danger,
            ));
        }
        if !removed.is_empty() {
            buttons.push(button(
                &format!("readmit:{id}"),
                "Let a player back",
                Style::Secondary,
            ));
        }
        buttons.push(button("keep", "Done", Style::Secondary));
        [Block::Text(text), Block::Buttons(buttons)]
    }

    // The player of the typed name among these.
    fn named<'a>(
        &self,
        press: &Press,
        mut players: impl Iterator<Item = &'a PlayerUuid>,
    ) -> Result<PlayerUuid, String> {
        let typed = press.values.first().map_or("", |name| name.trim());
        let named = players.find(|uuid| {
            let name = self.shown_name(uuid);
            name.plain().eq_ignore_ascii_case(typed)
        });
        named
            .copied()
            .ok_or_else(|| OutsideText::from(typed).to_string())
    }

    pub(super) fn remove_player(
        &mut self,
        id: u64,
        panel: NonZeroU64,
        press: &Press,
        now: Instant,
    ) -> Result<Vec<Action>, String> {
        let Some(competition) = self.open_competitions().find(|open| open.id == id) else {
            return Ok(vec![]);
        };
        let uuid = self
            .named(press, competition.sign_ups.iter())
            .map_err(|name| format!("Nobody named {name} is signed up. Check the spelling."))?;
        let player = self.shown_name(&uuid);
        let what = what(&competition.name);
        let texts = (format!("{player} signed up"), format!("{player} removed"));
        Ok(
            self.change_kept(panel, press, now, what, Area::Competitions, |core| {
                let written = core.competitions.write(id, |competition| {
                    competition.sign_ups.remove(&uuid);
                    competition.removed_players.insert(uuid);
                })?;
                Some((texts.0, texts.1, written))
            }),
        )
    }

    // The player signs up again on their own.
    pub(super) fn readmit_player(
        &mut self,
        id: u64,
        panel: NonZeroU64,
        press: &Press,
        now: Instant,
    ) -> Result<Vec<Action>, String> {
        let Some(competition) = self.open_competitions().find(|open| open.id == id) else {
            return Ok(vec![]);
        };
        let uuid = self
            .named(press, competition.removed_players.iter())
            .map_err(|name| format!("Nobody named {name} was removed. Check the spelling."))?;
        let player = self.shown_name(&uuid);
        let what = what(&competition.name);
        let texts = (
            format!("{player} removed"),
            format!("{player} can sign up again"),
        );
        Ok(
            self.change_kept(panel, press, now, what, Area::Competitions, |core| {
                let written = core.competitions.write(id, |competition| {
                    competition.removed_players.remove(&uuid);
                })?;
                Some((texts.0, texts.1, written))
            }),
        )
    }
}
