use super::cards::{YELLOW, notification};
use super::{Action, Core, PlayerUuid};

impl Core {
    // A link holds the UUID, so only the shown name changes. Members see the new name in
    // guild chat anyway, so only officers hear about it.
    pub(super) fn name_changed(&mut self, uuid: PlayerUuid, old: &str, new: &str) -> Vec<Action> {
        let Some(link) = self.link_of_uuid(uuid).cloned() else {
            return vec![];
        };
        // The member list syncs the link once it takes a pending name, right after this. Until
        // then, the player counts as outside the guild.
        let mut actions = if self.member_list_pending(new) {
            Vec::new()
        } else {
            self.sync_link(&link)
        };
        if let Some(channel) = self.settings.officer_channel() {
            let text = format!("{old} is now {new}");
            actions.extend(self.post_card(channel, notification(&text, Some(uuid), YELLOW)));
        }
        actions
    }
}
