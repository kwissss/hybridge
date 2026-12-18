use std::time::Instant;

use super::directory::{UuidUse, valid_uuid};
use super::embeds::{YELLOW, alert};
use super::{Action, Core, Link};

// Links, link notices, and mutes held the name before they held the UUID. A name without a
// UUID keeps its rows as they are, so no link is lost, and staff hear about it.
impl Core {
    pub(super) fn convert_stored_names(&mut self, now: Instant) -> Vec<Action> {
        let mut names: Vec<String> = self
            .links
            .links
            .iter()
            .chain(&self.auto_links.notices)
            .filter(|link| link.uuid.is_none())
            .map(|link| link.minecraft.to_ascii_lowercase())
            .chain(
                self.mutes
                    .until
                    .keys()
                    .filter(|key| !valid_uuid(key))
                    .cloned(),
            )
            .collect();
        names.sort();
        names.dedup();
        names
            .into_iter()
            .flat_map(|name| self.find_uuid(&name, UuidUse::Stored, now))
            .collect()
    }

    pub(super) fn stored_found(
        &mut self,
        player: &str,
        uuid: Result<String, String>,
        now: Instant,
    ) -> Vec<Action> {
        let uuid = match uuid {
            Ok(uuid) => uuid,
            Err(text) => {
                let text = format!(
                    "The links and mutes of {player} stay under the name, because the player directory found no UUID. {text}"
                );
                return vec![Action::alert(alert(text, YELLOW))];
            }
        };
        let mut actions = Vec::new();
        if give_uuid(&mut self.links.links, player, &uuid) {
            actions.push(self.save_links());
        }
        if give_uuid(&mut self.auto_links.notices, player, &uuid) {
            actions.push(Action::SaveLinkNotices(self.auto_links.notices.clone()));
        }
        if let Some(until) = self.mutes.until.remove(&player.to_ascii_lowercase()) {
            self.mutes.until.insert(uuid, until);
            actions.push(self.save_mutes(now));
        }
        actions
    }
}

fn give_uuid(links: &mut [Link], player: &str, uuid: &str) -> bool {
    let mut given = false;
    for link in links {
        if link.uuid.is_none() && link.minecraft.eq_ignore_ascii_case(player) {
            link.uuid = Some(uuid.to_string());
            given = true;
        }
    }
    given
}
