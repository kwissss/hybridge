use super::panel_pages::Area;
use super::setting::{KEYS, Key, SettingValue};
use super::setting_controls::Form;
use super::setting_fields::Field;
use super::setting_value::SettingKind;

// What a setting is apart from its value: its name in the variables and the store, its label
// in the audit entries, the page that shows and resets it, and its field there.
pub(super) struct Spec {
    pub(super) name: &'static str,
    pub(super) label: &'static str,
    pub(super) page: Area,
    pub(super) form: Option<Form>,
    pub(super) field: Field,
}

impl Key {
    pub fn name(self) -> &'static str {
        self.spec().name
    }

    pub fn from_name(name: &str) -> Option<Key> {
        KEYS.into_iter().find(|key| key.name() == name)
    }

    pub fn label(self) -> &'static str {
        self.spec().label
    }

    pub(super) fn page(self) -> Area {
        self.spec().page
    }

    pub(super) fn field(self) -> Field {
        self.spec().field
    }

    pub(super) fn form(self) -> Option<Form> {
        self.spec().form
    }

    pub fn parse(self, text: &str) -> Result<SettingValue, String> {
        // The databases and variables of older installs can hold these words.
        let text = match (self, text.trim()) {
            (Key::ChatLook, "embed") => "card",
            (Key::LoginNotices, "latest") => "grouped",
            _ => text,
        };
        self.kind().parse(text)
    }

    // The value of the store's text, or the default when the text is missing or unreadable.
    pub fn read(self, text: Option<&str>) -> SettingValue {
        text.and_then(|text| self.parse(text).ok())
            .unwrap_or_else(|| self.default_value())
    }

    // The value as the store keeps it, or None for the default.
    pub fn stored(self, value: &SettingValue) -> Option<String> {
        (*value != self.default_value()).then(|| value.encode())
    }

    // A channel or a role, which belongs to the bridge's Discord server.
    pub(super) fn server_bound(self) -> bool {
        matches!(
            self.kind(),
            SettingKind::Channel
                | SettingKind::ChannelOrGuild
                | SettingKind::Role
                | SettingKind::Roles
                | SettingKind::Ranks
        )
    }

    pub fn role_sync(self) -> bool {
        matches!(
            self,
            Key::VerifiedRole
                | Key::GuildMemberRoles
                | Key::JoinRoles
                | Key::RankRoles
                | Key::SyncNicknames
                | Key::NicknameExemptRoles
        )
    }
}

// A value in the store's text as the panel shows it, such as in the change history.
pub fn describe(key: Key, text: Option<&str>) -> String {
    key.read(text).describe()
}
