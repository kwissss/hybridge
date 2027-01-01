use azalea::FormattedText;
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::game_type::GameMode;
use azalea::protocol::common::player_spawn_info::CommonPlayerSpawnInfo;
use azalea::protocol::packets::game::{
    ClientboundContainerClose, ClientboundContainerSetContent, ClientboundContainerSetSlot,
    ClientboundGamePacket, ClientboundLogin, ClientboundOpenScreen, ClientboundRespawn,
    ClientboundStartConfiguration,
};
use azalea::registry::builtin::{ItemKind, MenuKind};
use azalea::registry::data::DimensionKind;
use azalea::registry::item::ItemStack;
use azalea::registry::item::components::{CustomName, Lore};
use serde_json::{Value, json};

use super::{Menus, menu_item};
use crate::bridge::{Event, GameMenu, GameMenuItem};

fn text(component: Value) -> FormattedText {
    serde_json::from_value(component).unwrap()
}

fn colored(color: &str, text: &str) -> Value {
    json!({"text": "", "italic": false, "extra": [{"text": text, "color": color}]})
}

// The name and the text lines are captured on 2026-12-30. The colors are made up.
#[test]
fn an_item_of_a_menu_gives_its_name_and_its_text_lines_without_colors() {
    let lines = [
        "Change who can private message you.",
        "",
        "Options:",
        "   Max (Staff, Best Friends)",
        "   High (Staff, Friends)",
        "   Medium (Staff, Friends, Guild)",
        "   Low (Staff, Friends, Guild, Party)",
        "➠ None (Anyone)",
        "",
        "Click to change!",
    ];
    let marked = json!({"text": "", "extra": [
        {"text": "➠ ", "color": "green"},
        {"text": "None ", "color": "yellow"},
        {"text": "(Anyone)", "color": "gray"},
    ]});
    let lore = lines.iter().map(|&line| match line {
        "➠ None (Anyone)" => text(marked.clone()),
        line => text(colored("gray", line)),
    });
    let sign = ItemStack::new(ItemKind::OakSign, 1)
        .with_component(CustomName {
            name: text(colored("green", "Private Message Privacy")),
        })
        .with_component(Lore {
            lines: lore.collect(),
        });
    let expected = GameMenuItem {
        slot: 37,
        name: "Private Message Privacy".into(),
        lines: lines.map(String::from).to_vec(),
    };
    assert_eq!(menu_item(37, &sign), Some(expected));
}

#[test]
fn an_item_without_text_lines_has_none_and_one_without_a_name_is_left_out() {
    let named = ItemStack::new(ItemKind::Arrow, 1).with_component(CustomName {
        name: text(json!("Go Back")),
    });
    let expected = GameMenuItem {
        slot: 48,
        name: "Go Back".into(),
        lines: Vec::new(),
    };
    assert_eq!(menu_item(48, &named), Some(expected));
    assert_eq!(menu_item(3, &ItemStack::new(ItemKind::Arrow, 1)), None);
    assert_eq!(menu_item(4, &ItemStack::Empty), None);
}

fn named(name: &str, line: &str) -> ItemStack {
    ItemStack::new(ItemKind::OakSign, 1)
        .with_component(CustomName {
            name: text(json!(name)),
        })
        .with_component(Lore {
            lines: vec![text(json!(line))],
        })
}

fn privacy(value: &str) -> ItemStack {
    named("Private Message Privacy", &format!("➠ {value}"))
}

// All items of a menu with 9 slots, and of the 36 slots of the player.
fn filled(state_id: u32, item: ItemStack) -> ClientboundGamePacket {
    let mut items = vec![ItemStack::Empty; 9 + 36];
    items[4] = item;
    ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
        container_id: 3,
        state_id,
        items,
        carried_item: ItemStack::Empty,
    })
}

fn changed(state_id: u32, item_stack: ItemStack) -> ClientboundGamePacket {
    ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
        container_id: 3,
        state_id,
        slot: 4,
        item_stack,
    })
}

// The core knows the menu, with the value High.
fn open_menu() -> Menus {
    let menus = Menus::default();
    menus.read(&ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
        container_id: 3,
        menu_type: MenuKind::Generic9x1,
        title: text(json!("Social Settings")),
    }));
    assert_eq!(menus.take(), None);
    menus.read(&filled(1, privacy("High")));
    let menu = GameMenu {
        container: 3,
        title: "Social Settings".into(),
        items: vec![GameMenuItem {
            slot: 4,
            name: "Private Message Privacy".into(),
            lines: vec!["➠ High".into()],
        }],
    };
    assert_eq!(menus.take(), Some(Event::GameMenuOpened(menu)));
    menus
}

fn spawn() -> CommonPlayerSpawnInfo {
    CommonPlayerSpawnInfo {
        dimension_type: DimensionKind::Overworld,
        dimension: "world".into(),
        game_type: GameMode::Adventure,
        previous_game_type: None.into(),
        is_flat: false,
        last_death_location: None,
        portal_cooldown: 0,
        sea_level: 63,
    }
}

#[test]
fn a_menu_closes_when_hypixel_closes_it_or_moves_the_account() {
    let login = ClientboundLogin {
        entity_id: MinecraftEntityId(1),
        hardcore: false,
        levels: Vec::new(),
        max_players: 100,
        chunk_radius: 8,
        simulation_distance: 8,
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        common: spawn(),
        online_mode: true,
        enforces_secure_chat: false,
    };
    let respawn = ClientboundRespawn {
        common: spawn(),
        data_to_keep: 0,
    };
    let cases = [
        (
            "close",
            ClientboundGamePacket::ContainerClose(ClientboundContainerClose { container_id: 3 }),
        ),
        ("login", ClientboundGamePacket::Login(login)),
        ("respawn", ClientboundGamePacket::Respawn(respawn)),
        (
            "configuration",
            ClientboundGamePacket::StartConfiguration(ClientboundStartConfiguration),
        ),
    ];
    let left_open: Vec<&str> = cases
        .iter()
        .filter(|(_, packet)| {
            let menus = open_menu();
            menus.read(packet);
            menus.click(3, 4).is_some() || menus.take() != Some(Event::GameMenuClosed)
        })
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(left_open, Vec::<&str>::new());
}

#[test]
fn a_click_goes_out_only_while_the_slot_holds_the_item_that_the_core_read() {
    let high = || privacy("High");
    let cases = [
        ("no change", None, Some(1)),
        ("the same item", Some(changed(2, high())), Some(2)),
        ("the same items", Some(filled(2, high())), Some(2)),
        ("another value", Some(changed(2, privacy("Low"))), None),
        ("other items", Some(filled(2, privacy("Low"))), None),
        (
            "another item",
            Some(changed(2, named("Go Back", "➠ High"))),
            None,
        ),
        ("no item", Some(changed(2, ItemStack::Empty)), None),
    ];
    for (change, packet, state_id) in cases {
        let menus = open_menu();
        if let Some(packet) = packet {
            menus.read(&packet);
        }
        let click = menus.click(3, 4);
        assert_eq!(click.map(|click| click.state_id), state_id, "{change}");
        assert_eq!(menus.click(2, 4), None, "{change}");
        assert_eq!(menus.click(3, 5), None, "{change}");
    }
}
