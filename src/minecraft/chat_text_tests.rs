use serde_json::{Value, json};

use super::chat_text;

const PROFILE: &str = "/viewprofile 5f1d3c2a-7b64-4e0f-9a8d-c0b1e2f3a4d5";
const AUTHOR: &str = "5f1d3c2a7b644e0f9a8dc0b1e2f3a4d5";
const OTHER_PROFILE: &str = "/viewprofile 0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";

fn runs(command: &str) -> Value {
    json!({"action": "run_command", "command": command})
}

// The components of the bridge account's own lines, captured on 2026-12-29, with another name and
// UUID. A line of another player is assumed to have the same shape.
fn chat_line(chat: &str, color: &str, click_event: &Value, message: &Value) -> Value {
    json!({"text": "", "strikethrough": false, "extra": [
        {
            "text": "",
            "strikethrough": false,
            "click_event": click_event,
            "hover_event": {"action": "show_text", "value": {"text": "", "extra": [
                {"text": "", "strikethrough": false, "extra": [
                    {"text": "Click here to view ", "color": "yellow"},
                    {"text": "Lanternmoth", "color": "green"},
                    {"text": "'s profile", "color": "yellow"},
                ]},
            ]}},
            "extra": [{"text": "", "extra": [
                {"text": chat, "color": color},
                {"text": "[VIP", "color": "green"},
                {"text": "+", "color": "gold"},
                {"text": "] Lanternmoth ", "color": "green"},
                {"text": "[GM]", "color": "gray"},
                {"text": ": ", "color": "white"},
            ]}],
        },
        message,
    ]})
}

fn said(text: &str) -> Value {
    json!({
        "text": text,
        "bold": false,
        "italic": false,
        "underlined": false,
        "strikethrough": false,
        "obfuscated": false,
    })
}

#[test]
fn only_the_profile_link_at_the_start_of_a_line_names_its_sender() {
    let hi = said("hi");
    let guild =
        |click: &Value, message: &Value| chat_line("Guild > ", "dark_green", click, message);
    let linked = |command: &str| json!({"text": "hi", "click_event": runs(command)});
    let cases = [
        (
            "captured: guild chat",
            guild(
                &runs(PROFILE),
                &said("Bridge is online. Updated to version 0.2.0"),
            ),
            "Guild > [VIP+] Lanternmoth [GM]: Bridge is online. Updated to version 0.2.0",
            Some(AUTHOR),
        ),
        (
            "captured: officer chat",
            chat_line(
                "Officer > ",
                "dark_aqua",
                &runs(PROFILE),
                &said("seventeen purple umbrellas over there"),
            ),
            "Officer > [VIP+] Lanternmoth [GM]: seventeen purple umbrellas over there",
            Some(AUTHOR),
        ),
        (
            "a typed command",
            guild(&Value::Null, &said(PROFILE)),
            "Guild > [VIP+] Lanternmoth [GM]: /viewprofile 5f1d3c2a-7b64-4e0f-9a8d-c0b1e2f3a4d5",
            None,
        ),
        (
            "a link in the message",
            guild(&Value::Null, &linked(OTHER_PROFILE)),
            "Guild > [VIP+] Lanternmoth [GM]: hi",
            None,
        ),
        (
            "a link in the message after the author's",
            guild(&runs(PROFILE), &linked(OTHER_PROFILE)),
            "Guild > [VIP+] Lanternmoth [GM]: hi",
            Some(AUTHOR),
        ),
        (
            "a link in the message after an unreadable one",
            guild(&runs("/viewprofile Lanternmoth"), &linked(OTHER_PROFILE)),
            "Guild > [VIP+] Lanternmoth [GM]: hi",
            None,
        ),
        (
            "a cut UUID",
            guild(&runs("/viewprofile 5f1d3c2a-7b64-4e0f-9a8d"), &hi),
            "Guild > [VIP+] Lanternmoth [GM]: hi",
            None,
        ),
        (
            "another command",
            guild(&runs("/msg 5f1d3c2a-7b64-4e0f-9a8d-c0b1e2f3a4d5"), &hi),
            "Guild > [VIP+] Lanternmoth [GM]: hi",
            None,
        ),
        (
            "a command that a click only suggests",
            guild(
                &json!({"action": "suggest_command", "command": PROFILE}),
                &hi,
            ),
            "Guild > [VIP+] Lanternmoth [GM]: hi",
            None,
        ),
    ];
    for (name, mut component, text, sender) in cases {
        let author = &mut component["extra"][0];
        if author["click_event"].is_null() {
            author.as_object_mut().unwrap().remove("click_event");
        }
        let line = chat_text(&serde_json::from_value(component).unwrap());
        assert_eq!(line.text, text, "{name}");
        assert_eq!(
            line.sender.as_ref().map(|uuid| uuid.as_str()),
            sender,
            "{name}"
        );
    }
}
