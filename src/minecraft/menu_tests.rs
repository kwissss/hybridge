use azalea::FormattedText;
use azalea::registry::builtin::ItemKind;
use azalea::registry::item::ItemStack;
use azalea::registry::item::components::{CustomName, Lore};
use serde_json::{Value, json};

use super::menu_item;
use crate::bridge::GameMenuItem;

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
