// One entry gives a setting its key, its member and kind in Settings, the name of its test
// builder, the view that its getter gives of a list or a text, its default, and its spec.
macro_rules! settings {
    ($(
        $key:ident $member:ident $builder:ident: $kind:ident($type:ty) $(-> &$shown:ty)? = $default:expr,
            $name:literal, $label:literal, $page:ident, $form:expr, $field:expr;
    )*) => {
        // The settings that /config changes.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Key {
            $($key,)*
        }

        pub const KEYS: [Key; [$(Key::$key),*].len()] = [$(Key::$key),*];

        #[derive(Clone)]
        pub struct Settings {
            $($member: $type,)*
            // Where each panel setting came from. A variable locks its setting in the panel.
            sources: Vec<(Key, Source)>,
            // Which keys for the Hypixel API the admin set.
            hypixel_keys: ByKey<bool>,
            // The wall clock at the start, for the times in the change history.
            wall_start: SystemTime,
            // The bridge's Discord server from a variable.
            server: Option<NonZeroU64>,
            // The version of the running build, which a test sets.
            version: &'static str,
            // The Discord users who are admins without a role, which only a variable sets.
            admin_users: Vec<NonZeroU64>,
            // The scheduled backups to keep, or 0 for none.
            backups: u32,
            // Whether the bridge reads the releases of Hybridge, which only a variable turns off.
            update_check: bool,
            // Whether admins have /raw, which only a variable turns on.
            raw_commands: bool,
            // The webhook of live tests, whose messages count as those of a member.
            test_webhook: Option<NonZeroU64>,
        }

        impl Default for Settings {
            // Every panel setting at its default, and nothing else known yet.
            fn default() -> Self {
                Settings {
                    $($member: $default,)*
                    sources: Vec::new(),
                    hypixel_keys: ByKey::default(),
                    wall_start: UNIX_EPOCH,
                    server: None,
                    version: VERSION,
                    admin_users: Vec::new(),
                    backups: 0,
                    update_check: false,
                    raw_commands: false,
                    test_webhook: None,
                }
            }
        }

        impl Settings {
            $(getter!($member: $type $(, &$shown)?);)*

            pub fn get(&self, key: Key) -> SettingValue {
                match key {
                    $(Key::$key => setting_value!($kind($type), self.$member.clone()),)*
                }
            }

            pub fn set(&mut self, key: Key, value: SettingValue) {
                match (key, value) {
                    $((Key::$key, SettingValue::$kind(value, ..)) => {
                        self.$member = member_value!($kind, value)
                    })*
                    (key, value) => unreachable!("{value:?} is not a value of {key:?}"),
                }
            }
        }

        impl Key {
            pub fn default_value(self) -> SettingValue {
                match self {
                    $(Key::$key => setting_value!($kind($type), $default),)*
                }
            }

            pub fn kind(self) -> SettingKind {
                match self {
                    $(Key::$key => setting_kind!($kind($type)),)*
                }
            }

            pub(super) fn spec(self) -> Spec {
                match self {
                    $(Key::$key => Spec {
                        name: $name,
                        label: $label,
                        page: Area::$page,
                        form: $form,
                        field: $field,
                    },)*
                }
            }
        }

        #[cfg(test)]
        builders!($($member $builder: $type),*);
    };
}

// A pick-one setting's member holds its own type, and its value holds the choice.
macro_rules! setting_value {
    (Pick($type:ty), $value:expr) => {
        SettingValue::Pick(PickOne::choice($value), <$type as PickOne>::CHOICES)
    };
    ($kind:ident($type:ty), $value:expr) => {
        SettingValue::$kind($value)
    };
}

macro_rules! member_value {
    (Pick, $value:ident) => {
        picked($value)
    };
    ($kind:ident, $value:ident) => {
        $value
    };
}

macro_rules! setting_kind {
    (Pick($type:ty)) => {
        SettingKind::Pick(<$type as PickOne>::CHOICES)
    };
    ($kind:ident($type:ty)) => {
        SettingKind::$kind
    };
}

macro_rules! getter {
    ($member:ident: $type:ty) => {
        pub fn $member(&self) -> $type {
            self.$member
        }
    };
    ($member:ident: $type:ty, &$shown:ty) => {
        pub fn $member(&self) -> &$shown {
            &self.$member
        }
    };
}

// The fields are private, so that the core changes a setting only through set. Tests build
// their settings with these.
#[cfg(test)]
macro_rules! builders {
    ($($member:ident $builder:ident: $type:ty),*) => {
        impl Settings {
            $(pub(super) fn $builder(mut self, value: $type) -> Self {
                self.$member = value;
                self
            })*
        }
    };
}

#[cfg(test)]
pub(super) use builders;
pub(super) use {getter, member_value, setting_kind, setting_value, settings};
