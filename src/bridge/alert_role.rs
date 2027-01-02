use super::log_entry::small_line;
use super::{Action, AlertKind, Core};

impl Core {
    // The card names the role too, because Discord pings only a role that the text mentions. A
    // new login prompt comes every 15 minutes, so only the first one pings.
    pub(super) fn ping_alert_role(&mut self, actions: &mut [Action]) {
        let role = self.settings.alert_role();
        let Some(role) = role.filter(|&role| !self.bot_reach().deleted(role)) else {
            return;
        };
        for action in actions {
            if let Action::Alert {
                channel: Some(_),
                kind,
                role: pinged,
                card,
                ..
            } = action
                && kind.pings_role()
                && (*kind != AlertKind::LoginPrompt
                    || !std::mem::replace(&mut self.bridge_account.prompt_counted, true))
            {
                *pinged = Some(role);
                let mention = format!("<@&{role}>");
                match small_line(card) {
                    Some(small) => small.push_str(&format!("\n{mention}")),
                    None => {
                        card.sections.push(mention);
                        card.spaced = true;
                    }
                }
            }
        }
    }
}
