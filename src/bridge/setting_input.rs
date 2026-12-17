use std::num::NonZeroU64;

use super::joining::{self, PLAYER};
use super::panel_pages::Control;
use super::setting::{self, Key, SettingValue};
use super::{Chat, Core, FormField, LinkEncoder, PanelResponse, durations, in_game};

impl Core {
    // The new value from a picker, a toggle, or a form.
    pub(super) fn new_value(
        &self,
        control: &Control,
        key: Key,
        values: &[String],
    ) -> Result<SettingValue, String> {
        let first = values.first().map(String::as_str).unwrap_or_default();
        let ids: Vec<NonZeroU64> = values.iter().filter_map(|id| id.parse().ok()).collect();
        Ok(match (control, self.settings.get(key)) {
            (Control::Toggle(_), SettingValue::Flag(on)) => SettingValue::Flag(!on),
            (Control::Set(_), SettingValue::Channel(_)) => {
                SettingValue::Channel(ids.first().copied())
            }
            (Control::Set(_), SettingValue::Role(_)) => SettingValue::Role(ids.first().copied()),
            (Control::Set(_), SettingValue::Roles(_)) => SettingValue::Roles(ids),
            (Control::Set(_), SettingValue::Links(_)) => SettingValue::Links(if first == "none" {
                LinkEncoder::Placeholder
            } else {
                LinkEncoder::Pridge
            }),
            (Control::Text(_), SettingValue::Prefix(_)) => {
                let prefix = first.trim();
                if prefix.is_empty() || prefix.len() > 5 || prefix.contains(char::is_whitespace) {
                    return Err("Write the prefix as 1 to 5 characters without spaces.".into());
                }
                SettingValue::Prefix(prefix.into())
            }
            (Control::Text(_), SettingValue::Words(_)) => {
                SettingValue::Words(setting::words(first))
            }
            (Control::Text(_), SettingValue::Level(_)) => SettingValue::Level(
                first
                    .trim()
                    .parse()
                    .map_err(|_| "Write the level as a whole number, such as 100.")?,
            ),
            (Control::Text(_), SettingValue::Template(_)) => SettingValue::Template(
                joining::welcome_template(first, &self.settings.filtered_words)?,
            ),
            (Control::Text(_), SettingValue::Duration(_)) => {
                SettingValue::Duration(durations::parse(first).ok_or(durations::UNREADABLE)?)
            }
            (Control::Text(_), SettingValue::Limit(_)) => match first.trim() {
                off if off.eq_ignore_ascii_case("off") => SettingValue::Limit(None),
                number => SettingValue::Limit(Some(
                    number
                        .parse()
                        .map_err(|_| "Write the limit as a whole number, such as 10, or off.")?,
                )),
            },
            (Control::Text(_), SettingValue::Condition(_)) => match first.trim() {
                off if off.eq_ignore_ascii_case("off") => SettingValue::Condition(None),
                number => SettingValue::Condition(Some(
                    number
                        .parse()
                        .ok()
                        .filter(|number| *number > 0)
                        .ok_or("Write a whole number above 0, such as 30, or off.")?,
                )),
            },
            _ => return Err("This control does not change that setting.".into()),
        })
    }

    pub(super) fn form(&self, panel: NonZeroU64, key: Key) -> Option<PanelResponse> {
        let (title, field) = match self.settings.get(key) {
            SettingValue::Prefix(prefix) => (
                "Command prefix",
                FormField {
                    label: "Prefix for commands in the game".into(),
                    value: prefix,
                    long: false,
                    max_length: 5,
                    required: true,
                },
            ),
            SettingValue::Words(words) => (
                "Filtered words",
                FormField {
                    label: "One word or phrase per line".into(),
                    value: words.join("\n"),
                    long: true,
                    max_length: 4000,
                    required: false,
                },
            ),
            SettingValue::Level(level) => (
                "Minimum SkyBlock level",
                FormField {
                    label: "Level for auto-accept, 0 for none".into(),
                    value: level.to_string(),
                    long: false,
                    max_length: 3,
                    required: true,
                },
            ),
            SettingValue::Template(template) => (
                "Welcome message",
                FormField {
                    label: format!("{PLAYER} becomes the player's name"),
                    value: template,
                    long: true,
                    max_length: in_game::line_room(Chat::Guild) as u16,
                    required: true,
                },
            ),
            SettingValue::Duration(length) => (
                "Longest inactivity notice",
                FormField {
                    label: "Duration, such as 30d or 2 weeks".into(),
                    value: durations::hypixel(length),
                    long: false,
                    max_length: 32,
                    required: true,
                },
            ),
            SettingValue::Limit(most) => {
                let (title, actions) = match key {
                    Key::KickLimit => ("Kick limit", "Kicks"),
                    Key::MuteLimit => ("Mute limit", "Mutes"),
                    _ => ("Ban limit", "Bans"),
                };
                let field = FormField {
                    label: format!("{actions} a day for each officer, or off"),
                    value: most.map_or("off".into(), |most| most.to_string()),
                    long: false,
                    max_length: 5,
                    required: true,
                };
                (title, field)
            }
            SettingValue::Condition(number) => {
                let (title, label) = match key {
                    Key::PurgeLastSeen => ("Last seen condition", "Most days since last seen"),
                    Key::PurgeExperience => (
                        "Guild experience condition",
                        "Least guild experience in 7 days",
                    ),
                    _ => (
                        "New member protection",
                        "Days that a new member is protected",
                    ),
                };
                let field = FormField {
                    label: format!("{label}, or off"),
                    value: number.map_or("off".into(), |number| number.to_string()),
                    long: false,
                    max_length: 10,
                    required: true,
                };
                (title, field)
            }
            _ => return None,
        };
        Some(PanelResponse::Form {
            id: Control::Text(key).id(panel),
            title: title.into(),
            fields: vec![field],
        })
    }
}
