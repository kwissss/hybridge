use std::io::Cursor;
use std::sync::{Arc, Mutex, MutexGuard};

use azalea::app::{App, Plugin, Update};
use azalea::buf::{AzBuf, Ctx};
use azalea::ecs::prelude::{MessageReader, Query};
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::protocol::packets::game::{ClientboundGamePacket, ServerboundCustomPayload};
use tracing::{info, warn};

use super::State;

// Hypixel's Mod API tells a client that registers for it on which server the player is: once as
// the answer, and then after each move.
const CHANNEL: &str = "hyevent:location";
// The version of the packet, one event, and the event's name with its length and its version.
const REGISTRATION: &[u8] = b"\x01\x01\x10hyevent:location\x01";
const VERSION: u8 = 1;
const LIMBO: &str = "limbo";

// Whether the bridge account is in Limbo, by the newest location event that the core does not
// know yet. Only the newest one counts, so nothing waits for the core. The lock is one of its
// own, because the system below holds azalea's world, which the handler takes under the lock of
// its session.
#[derive(Clone, Default)]
pub(super) struct NewLocation(Arc<Mutex<Option<bool>>>);

impl NewLocation {
    pub(super) fn take(&self) -> Option<bool> {
        self.in_limbo().take()
    }

    fn in_limbo(&self) -> MutexGuard<'_, Option<bool>> {
        self.0
            .lock()
            .expect("nothing panics while it holds the lock")
    }
}

pub(super) fn registration() -> ServerboundCustomPayload {
    ServerboundCustomPayload {
        identifier: "hypixel:register".into(),
        data: REGISTRATION.to_vec().into(),
    }
}

pub(super) struct LocationEvents;

impl Plugin for LocationEvents {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, read_locations);
    }
}

fn read_locations(mut packets: MessageReader<ReceiveGamePacketEvent>, states: Query<&State>) {
    for event in packets.read() {
        let ClientboundGamePacket::CustomPayload(payload) = &*event.packet else {
            continue;
        };
        if payload.identifier.to_string() != CHANNEL {
            continue;
        }
        let Some(server) = server_name(&payload.data) else {
            let body = payload.data.escape_ascii().to_string();
            warn!(body, "cannot read a location event of Hypixel");
            continue;
        };
        info!(server, "Hypixel named the server of the bridge account");
        if let Ok(state) = states.get(event.entity) {
            *state.location.in_limbo() = Some(server == LIMBO);
        }
    }
}

// A location event holds whether it worked, its version, and the server's name with its length.
// The type, the lobby, the mode, and the map of the server follow.
pub(super) fn server_name(body: &[u8]) -> Option<String> {
    let [1, VERSION, rest @ ..] = body else {
        return None;
    };
    String::azalea_read(Ctx::default(), &mut Cursor::new(rest)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_location_event_names_the_server() {
        let long = "a".repeat(200);
        let long_body = [b"\x01\x01\xc8\x01", long.as_bytes(), b"\x00\x00\x00\x00"].concat();
        let cases: [(&str, &[u8], Option<&str>); 9] = [
            (
                "captured: Limbo",
                b"\x01\x01\x05limbo\x00\x00\x00\x00",
                Some("limbo"),
            ),
            (
                "captured: a lobby",
                b"\x01\x01\x0edynamiclobby8G\x01\tPROTOTYPE\x01\x0fprototypelobby1\x00\x00",
                Some("dynamiclobby8G"),
            ),
            ("a length of two bytes", &long_body, Some(&long)),
            ("a failure", b"\x00\x01", None),
            (
                "another version",
                b"\x01\x02\x05limbo\x00\x00\x00\x00",
                None,
            ),
            ("a cut name", b"\x01\x01\x05lim", None),
            (
                "an endless length",
                b"\x01\x01\xff\xff\xff\xff\xff\xff",
                None,
            ),
            ("no UTF-8", b"\x01\x01\x02\xff\xfe\x00\x00\x00\x00", None),
            ("nothing", b"", None),
        ];
        for (name, body, server) in cases {
            assert_eq!(server_name(body).as_deref(), server, "{name}");
        }
    }
}
