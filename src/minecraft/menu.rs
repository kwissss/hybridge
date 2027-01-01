use std::sync::{Arc, Mutex, MutexGuard};

use azalea::Client;
use azalea::app::{App, Plugin, Update};
use azalea::container::handle::ContainerHandleRef;
use azalea::ecs::prelude::{MessageReader, Query};
use azalea::inventory::operations::ClickType;
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::protocol::packets::game::s_container_click::{HashedStack, ServerboundContainerClick};
use azalea::protocol::packets::game::{
    ClientboundContainerSetContent, ClientboundContainerSetSlot, ClientboundGamePacket,
    ClientboundOpenScreen,
};
use azalea::registry::item::components::{CustomName, Lore};
use azalea::registry::item::{ItemComponentsExt, ItemStack};

use super::State;
use super::chat_text::chat_text;
use crate::bridge::{Event, GameMenu, GameMenuItem};

// The slots of the player's own inventory, which Minecraft adds after those of each menu.
const OWN_SLOTS: usize = 36;

pub enum MenuInput {
    Click { container: i32, slot: u16 },
    Close { container: i32 },
}

struct OpenMenu {
    container: i32,
    title: String,
    // Hypixel's number of the last change of the items, which a click names.
    state_id: u32,
    // Empty until Hypixel sends them, right after it opens the menu.
    items: Vec<ItemStack>,
    // None until the core got the menu.
    reported: Option<GameMenu>,
}

impl OpenMenu {
    fn seen(&self) -> GameMenu {
        let slots = self.items.len().saturating_sub(OWN_SLOTS);
        GameMenu {
            container: self.container,
            title: self.title.clone(),
            items: (0..)
                .zip(&self.items[..slots])
                .filter_map(|(slot, item)| menu_item(slot, item))
                .collect(),
        }
    }

    // What Minecraft sends for a left click on an item with an empty cursor: the item leaves its
    // slot for the cursor. Hypixel does not let it leave, and sends its own state afterwards.
    fn click(&self, slot: u16) -> Option<ServerboundContainerClick> {
        let item = self.items.get(usize::from(slot))?;
        let now = menu_item(slot, item)?;
        // Hypixel can change the items of an open menu, and the core chose by what it read.
        if !self.reported.as_ref()?.items.contains(&now) {
            return None;
        }
        Some(ServerboundContainerClick {
            container_id: self.container,
            state_id: self.state_id,
            slot_num: i16::try_from(slot).ok()?,
            button_num: 0,
            click_type: ClickType::Pickup,
            changed_slots: [(slot, HashedStack(None))].into_iter().collect(),
            carried_item: HashedStack::from_item_stack(item),
        })
    }
}

#[derive(Default)]
struct Seen {
    open: Option<OpenMenu>,
    // The core does not know yet that Hypixel closed a menu.
    closed: bool,
}

// The menu that Hypixel shows the bridge account. azalea keeps one too, but it takes no state
// number from the packet with all items, and a click has to name that number. So the bridge reads
// the packets itself and writes the click itself, and azalea's own state stays as azalea made it.
// The lock is one of its own, and nothing takes azalea's world under it, for the reason that
// NewLocation gives.
#[derive(Clone, Default)]
pub(super) struct Menus(Arc<Mutex<Seen>>);

impl Menus {
    // Only the newest change counts, so nothing waits for the core.
    pub(super) fn take(&self) -> Option<Event> {
        let mut seen = self.lock();
        let closed = std::mem::take(&mut seen.closed);
        if let Some(menu) =
            (seen.open.as_mut()).filter(|menu| menu.reported.is_none() && !menu.items.is_empty())
        {
            let reported = menu.reported.insert(menu.seen());
            return Some(Event::GameMenuOpened(reported.clone()));
        }
        closed.then_some(Event::GameMenuClosed)
    }

    // The connection ended, and its menu with it.
    pub(super) fn clear(&self) {
        *self.lock() = Seen::default();
    }

    pub(super) fn read(&self, packet: &ClientboundGamePacket) {
        match packet {
            ClientboundGamePacket::OpenScreen(open) => self.opened(open),
            ClientboundGamePacket::ContainerSetContent(content) => self.filled(content),
            ClientboundGamePacket::ContainerSetSlot(change) => self.slot_changed(change),
            // Minecraft closes the open menu, whichever ID the packet names.
            ClientboundGamePacket::ContainerClose(_) => self.closed(),
            // A move to another server closes it without that packet.
            ClientboundGamePacket::Login(_)
            | ClientboundGamePacket::Respawn(_)
            | ClientboundGamePacket::StartConfiguration(_) => self.closed(),
            _ => {}
        }
    }

    pub(super) fn click(&self, container: i32, slot: u16) -> Option<ServerboundContainerClick> {
        (self.lock().open.as_ref())
            .filter(|menu| menu.container == container)?
            .click(slot)
    }

    pub(super) fn run(&self, client: &Client, input: MenuInput) -> Option<Event> {
        match input {
            MenuInput::Click { container, slot } => {
                let Some(click) = self.click(container, slot) else {
                    return Some(Event::GameMenuNotOpen);
                };
                client.write_packet(click);
            }
            MenuInput::Close { container } => {
                let open = self
                    .lock()
                    .open
                    .take_if(|menu| menu.container == container)
                    .is_some();
                if open {
                    ContainerHandleRef::new(container, client.clone()).send_close();
                }
            }
        }
        None
    }

    fn opened(&self, open: &ClientboundOpenScreen) {
        self.lock().open = Some(OpenMenu {
            container: open.container_id,
            title: chat_text(&open.title).text,
            state_id: 0,
            items: Vec::new(),
            reported: None,
        });
    }

    fn filled(&self, content: &ClientboundContainerSetContent) {
        let mut seen = self.lock();
        let Some(menu) = (seen.open.as_mut()).filter(|menu| menu.container == content.container_id)
        else {
            return;
        };
        menu.items.clone_from(&content.items);
        menu.state_id = content.state_id;
    }

    fn slot_changed(&self, change: &ClientboundContainerSetSlot) {
        let mut seen = self.lock();
        let Some(menu) = (seen.open.as_mut()).filter(|menu| menu.container == change.container_id)
        else {
            return;
        };
        if let Some(item) = menu.items.get_mut(usize::from(change.slot)) {
            item.clone_from(&change.item_stack);
            menu.state_id = change.state_id;
        }
    }

    fn closed(&self) {
        let mut seen = self.lock();
        seen.closed |= seen.open.take().is_some();
    }

    fn lock(&self) -> MutexGuard<'_, Seen> {
        self.0
            .lock()
            .expect("nothing panics while it holds the lock")
    }
}

pub(super) struct GameMenus;

impl Plugin for GameMenus {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, read_menus);
    }
}

fn read_menus(mut packets: MessageReader<ReceiveGamePacketEvent>, states: Query<&State>) {
    for event in packets.read() {
        if let Ok(State { menus, .. }) = states.get(event.entity) {
            menus.read(&event.packet);
        }
    }
}

// None for an item without a name of its own, such as an empty slot.
pub(super) fn menu_item(slot: u16, item: &ItemStack) -> Option<GameMenuItem> {
    let name = item.get_component::<CustomName>()?;
    let lore = item.get_component::<Lore>();
    let lines = lore.map_or(&[][..], |lore| &lore.lines);
    Some(GameMenuItem {
        slot,
        name: chat_text(&name.name).text,
        lines: lines.iter().map(|line| chat_text(line).text).collect(),
    })
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
