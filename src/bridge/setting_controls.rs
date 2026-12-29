use std::num::NonZeroU64;

use super::panel_pages::Control;
use super::setting::{Key, SettingValue};
use super::{Core, FormField, PanelResponse, eight_ball_answers, joining};

// The form that changes a setting of text.
pub(super) struct Form {
    pub(super) title: &'static str,
    pub(super) label: &'static str,
    pub(super) long: bool,
    pub(super) max_length: u16,
}

pub(super) const fn short_form(
    title: &'static str,
    label: &'static str,
    max_length: u16,
) -> Option<Form> {
    Some(Form {
        title,
        label,
        long: false,
        max_length,
    })
}

// While Soopy commands are off, the command prefix can be the default Soopy prefix.
pub fn same_prefixes(value: impl Fn(Key) -> SettingValue) -> bool {
    value(Key::SoopyCommands) == SettingValue::Flag(true)
        && value(Key::Prefix) == value(Key::SoopyPrefix)
}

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
            (Control::ConfirmOff(_), SettingValue::Flag(_)) => SettingValue::Flag(false),
            (Control::Set(_), SettingValue::Channel(_)) => {
                SettingValue::Channel(ids.first().copied())
            }
            (Control::Set(_), SettingValue::Role(_)) => SettingValue::Role(ids.first().copied()),
            (Control::Set(_), SettingValue::Roles(_)) => SettingValue::Roles(ids),
            (Control::Set(_), SettingValue::Pick(..)) => key.parse(first)?,
            (Control::Text(_), _) if key.form().is_some() => match key.parse(first)? {
                // The filtered words can make the welcome message longer in the game.
                SettingValue::Template(text) => SettingValue::Template(joining::welcome_template(
                    &text,
                    self.settings.filtered_words(),
                )?),
                SettingValue::Answers(answers) => SettingValue::Answers(
                    eight_ball_answers::without_filtered(answers, self.settings.filtered_words())?,
                ),
                value => value,
            },
            _ => {
                return Err(
                    "That control can't change this setting. Run /config again for a new panel."
                        .into(),
                );
            }
        })
    }

    // Every change of a stored setting that can hold a prefix asks this first.
    pub(super) fn makes_same_prefixes(&self, changes: &[(Key, SettingValue)]) -> bool {
        let mut settings = self.settings.clone();
        for (key, new) in changes {
            if self.settings.locked(*key).is_none() {
                settings.set(*key, new.clone());
            }
        }
        // While it is the command prefix, Soopy commands can't turn on.
        if let [(Key::SoopyPrefix, _)] = changes {
            settings.set(Key::SoopyCommands, SettingValue::Flag(true));
        }
        let of_prefixes =
            |key: &Key| matches!(key, Key::Prefix | Key::SoopyPrefix | Key::SoopyCommands);
        changes.iter().any(|(key, _)| of_prefixes(key)) && same_prefixes(|key| settings.get(key))
    }

    pub(super) fn form(&self, panel: NonZeroU64, key: Key) -> Option<PanelResponse> {
        let form = key.form()?;
        let value = self.settings.get(key);
        Some(PanelResponse::Form {
            id: Control::Text(key).id(panel),
            title: form.title.into(),
            fields: vec![FormField {
                label: form.label.into(),
                value: value.form_text(),
                long: form.long,
                max_length: form.max_length,
                required: !matches!(value, SettingValue::Words(_) | SettingValue::Answers(_)),
            }],
        })
    }
}
