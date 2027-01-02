use azalea::app::{App, Plugin, Update};
use azalea::ecs::prelude::{MessageReader, Query};
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::protocol::packets::game::ClientboundGamePacket;
use tracing::debug;

use super::State;
use super::chat_text::chat_text;

pub(super) struct TabHeaders;

impl Plugin for TabHeaders {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, read_headers);
    }
}

fn read_headers(mut packets: MessageReader<ReceiveGamePacketEvent>, states: Query<&State>) {
    for event in packets.read() {
        let ClientboundGamePacket::TabList(list) = &*event.packet else {
            continue;
        };
        let header = chat_text(&list.header).text;
        debug!(header, "header of the tab list");
        if let Ok(state) = states.get(event.entity) {
            state.tab_header.set(header);
        }
    }
}
