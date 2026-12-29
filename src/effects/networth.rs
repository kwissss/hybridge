use super::Effects;
use crate::bridge::{Event, NetworthFailure, NetworthQuestion, PlayerUuid};

impl Effects {
    pub(super) fn calculate_networth(&self, player: PlayerUuid, question: NetworthQuestion) {
        let networth = self.networth.clone();
        let calculated = move |total| Event::NetworthCalculated { player, total };
        self.reply(calculated(Err(NetworthFailure::Other)), async move {
            calculated(networth.total(question).await)
        });
    }
}
