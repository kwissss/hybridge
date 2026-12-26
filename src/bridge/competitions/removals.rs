use std::num::NonZeroU64;
use std::time::Instant;

use crate::bridge::answer_style::plural;
use crate::bridge::commands::skyblock::and_list;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::member_list::Membership;
use crate::bridge::panel_pages::Area;
use crate::bridge::panel_view::{Block, Style};
use crate::bridge::{Action, Core, PlayerUuid, Press};

use super::Competition;
use super::cards::GONE;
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
            plural(competition.sign_ups.len() as u64, "player")
        );
        if competition.sign_up_until.is_some() {
            text.push_str(" After sign-ups close, letting a player back signs them up.");
        }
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
        let remove = format!("remove:{id}");
        let mut buttons = vec![button(&remove, "Remove a player", Style::Danger)];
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

    // Removes the player of the typed name, or lets them sign up again on their own. After sign-ups
    // close they can't, so letting them back signs them up. A removal also takes a guild member who
    // isn't signed up, because a player can leave right before it.
    pub(super) fn change_player(
        &mut self,
        id: u64,
        removes: bool,
        panel: NonZeroU64,
        press: &Press,
        now: Instant,
    ) -> Result<Vec<Action>, String> {
        let Some(competition) = self.open_competitions().find(|open| open.id == id) else {
            return Err(GONE.into());
        };
        let signs_up = !removes && !competition.takes_sign_ups(self.wall_time(now));
        let typed = press.values.first().map_or("", |name| name.trim());
        let named = |uuid: &PlayerUuid| {
            let name = self.shown_name(uuid);
            name.plain().eq_ignore_ascii_case(typed)
        };
        let removed = competition.removed_players.iter().copied().find(named);
        let signed_up = competition.sign_ups.iter().copied().find(named);
        let member = || {
            let uuid = self.uuid_of(typed)?;
            (self.membership(uuid) != Membership::Outside).then_some(uuid)
        };
        let name = OutsideText::from(typed);
        let (uuid, before, after) = if removes {
            match signed_up {
                Some(uuid) => (uuid, "signed up", "removed"),
                None if removed.is_some() => {
                    return Err(format!(
                        "{name} is already removed. \"Let a player back\" undoes that."
                    ));
                }
                None if self.member_list_pending(typed) => {
                    return Err(format!(
                        "Hybridge doesn't know the account of {name} yet. Try again later."
                    ));
                }
                None => {
                    let uuid = member().ok_or_else(|| {
                        format!(
                            "Nobody named {name} is signed up or in the guild. Check the spelling."
                        )
                    })?;
                    (uuid, "not signed up", "removed")
                }
            }
        } else {
            let uuid = removed
                .ok_or_else(|| format!("Nobody named {name} was removed. Check the spelling."))?;
            let after = if signs_up {
                "signed up"
            } else {
                "can sign up again"
            };
            (uuid, "removed", after)
        };
        let player = self.shown_name(&uuid);
        let what = what(&competition.name);
        let texts = (format!("{player} {before}"), format!("{player} {after}"));
        Ok(
            self.change_kept(panel, press, now, what, Area::Competitions, |core| {
                let written = core.competitions.write(id, |competition| {
                    if removes {
                        competition.sign_ups.remove(&uuid);
                        competition.removed_players.insert(uuid);
                    } else {
                        competition.removed_players.remove(&uuid);
                        if signs_up {
                            competition.sign_ups.insert(uuid);
                        }
                    }
                })?;
                Some((texts.0, texts.1, written))
            }),
        )
    }
}
