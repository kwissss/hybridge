use super::embeds::{YELLOW, notification_embed};
use super::{Action, Core};

impl Core {
    // A link holds the UUID, so only the shown name changes. Members see the new name in
    // guild chat anyway, so only officers hear about it.
    pub(super) fn name_changed(&mut self, uuid: &str, old: &str, new: &str) -> Vec<Action> {
        let Some(link) = self.link_of_uuid(uuid).cloned() else {
            return vec![];
        };
        let mut actions: Vec<Action> = self.sync_link(&link).into_iter().collect();
        if let Some(channel) = self.settings.officer_channel() {
            let text = format!("{old} is now {new}");
            actions.extend(self.post_now(channel, notification_embed(&text, Some(new), YELLOW)));
        }
        actions
    }
}
