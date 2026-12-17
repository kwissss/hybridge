use super::embeds::{YELLOW, notification_embed};
use super::{Action, Core, Link};

impl Core {
    // A link holds the name, not the UUID, so it moves to the new name. Members see the new
    // name in guild chat anyway, so only officers hear about it.
    pub(super) fn name_changed(&mut self, old: &str, new: &str) -> Vec<Action> {
        let Some(member) = self.links.of_player(old).map(|link| link.discord) else {
            return vec![];
        };
        let link = Link {
            discord: member,
            minecraft: new.to_string(),
        };
        let replaced = self.links.set(link.clone());
        let mut actions = vec![self.save_links()];
        actions.extend(self.sync_link(&link));
        actions.extend(replaced.iter().filter_map(|old| self.unsync(old.discord)));
        if let Some(channel) = self.settings.officer_channel {
            let text = format!("{old} is now {new}");
            actions.extend(self.post_now(channel, notification_embed(&text, Some(new), YELLOW)));
        }
        actions
    }
}
