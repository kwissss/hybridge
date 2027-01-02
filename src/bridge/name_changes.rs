use super::cards::small_lines;
use super::discord_text::OutsideText;
use super::head_places::head_place;
use super::{Action, Chat, Core, PlayerLog, PlayerUuid};

impl Core {
    // The other members see a name that they do not know, so the whole guild hears whose it is.
    pub(super) fn name_changed(&mut self, uuid: PlayerUuid, old: &str, new: &str) -> Vec<Action> {
        // A link holds the UUID, so only the shown name changes. The member list syncs the link
        // once it takes a pending name, right after this, or with the first list that has the
        // new name. Until then, `membership` can give MaybeRenamed for the player, which
        // keeps the roles.
        let pending = self.member_list_pending(new) || self.member_list_pending(old);
        let mut actions = match self.link_of_uuid(uuid).cloned() {
            Some(link) if !pending => self.sync_link(&link),
            _ => vec![],
        };
        let text = format!("{old} is now {new}");
        if let Some(channel) = self.settings.guild_channel() {
            let line = format!(
                "-# {}**{}** is now **{}**",
                head_place(Some(uuid)),
                OutsideText::from(old),
                OutsideText::from(new)
            );
            actions.extend(self.post_card(channel, small_lines(&[line])));
        }
        self.answer_in_game(Some(Chat::Guild), format!("{text}."));
        actions.push(Action::LogPlayer(PlayerLog::Renamed {
            uuid,
            old: old.into(),
            new: new.into(),
        }));
        actions
    }
}
