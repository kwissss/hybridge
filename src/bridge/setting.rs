use std::num::NonZeroU64;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::panel_pages::{Area, Control};
pub use super::setting_value::SettingValue;
use super::{Chat, Core, FormField, LinkEncoder, PanelResponse, in_game, joining};
use crate::config::Source;

pub const DEFAULT_PREFIX: &str = "!";

// The form that changes a setting of text.
pub(super) struct Form {
    title: &'static str,
    label: &'static str,
    long: bool,
    max_length: u16,
}

// What a setting is apart from its value: its name in the variables and the store, its label
// in the audit entries, and the page that resets it.
struct Spec {
    name: &'static str,
    label: &'static str,
    page: Area,
    form: Option<Form>,
}

// One entry gives a setting its key, its field and kind in Settings, its default, and its spec.
macro_rules! settings {
    ($(
        $key:ident $field:ident: $kind:ident($type:ty) = $default:expr,
            $name:literal, $label:literal, $page:ident, $form:expr;
    )*) => {
        // The settings that /config changes.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Key {
            $($key,)*
        }

        pub const KEYS: [Key; [$(Key::$key),*].len()] = [$(Key::$key),*];

        pub struct Settings {
            $(pub $field: $type,)*
            // Where each panel setting came from. A variable locks its setting in the panel.
            pub sources: Vec<(Key, Source)>,
            // Lookups need the admin's Hypixel API key.
            pub lookups: bool,
            // The wall clock at the start, for the times in the change history.
            pub wall_start: SystemTime,
        }

        impl Default for Settings {
            // Every panel setting at its default, and nothing else known yet.
            fn default() -> Self {
                Settings {
                    $($field: $default,)*
                    sources: Vec::new(),
                    lookups: false,
                    wall_start: UNIX_EPOCH,
                }
            }
        }

        impl Settings {
            pub fn get(&self, key: Key) -> SettingValue {
                match key {
                    $(Key::$key => SettingValue::$kind(self.$field.clone()),)*
                }
            }

            pub fn set(&mut self, key: Key, value: SettingValue) {
                match (key, value) {
                    $((Key::$key, SettingValue::$kind(value)) => self.$field = value,)*
                    (key, value) => unreachable!("{value:?} is not a value of {key:?}"),
                }
            }
        }

        impl Key {
            pub fn default_value(self) -> SettingValue {
                match self {
                    $(Key::$key => SettingValue::$kind($default),)*
                }
            }

            fn spec(self) -> Spec {
                match self {
                    $(Key::$key => Spec {
                        name: $name,
                        label: $label,
                        page: Area::$page,
                        form: $form,
                    },)*
                }
            }
        }
    };
}

const fn short_form(title: &'static str, label: &'static str, max_length: u16) -> Option<Form> {
    Some(Form {
        title,
        label,
        long: false,
        max_length,
    })
}

settings! {
    GuildChannel guild_channel: Channel(Option<NonZeroU64>) = None,
        "discord.guild_channel", "guild chat channel", Channels, None;
    OfficerChannel officer_channel: Channel(Option<NonZeroU64>) = None,
        "discord.officer_channel", "officer chat channel", Channels, None;
    LogChannel log_channel: Channel(Option<NonZeroU64>) = None,
        "discord.log_channel", "log channel", Channels, None;
    NotificationChannel notification_channel: ChannelOrGuild(Option<NonZeroU64>) = None,
        "guild_notifications.channel", "guild notifications channel", Channels, None;
    OfficerRoles officer_roles: Roles(Vec<NonZeroU64>) = Vec::new(),
        "discord.officer_roles", "officer roles", Access, None;
    AdminRoles admin_roles: Roles(Vec<NonZeroU64>) = Vec::new(),
        "discord.admin_roles", "admin roles", Access, None;
    // The roles and the nicknames of role sync are each off without their setting.
    VerifiedRole verified_role: Role(Option<NonZeroU64>) = None,
        "discord.verified_role", "verified role", Roles, None;
    GuildMemberRole guild_member_role: Role(Option<NonZeroU64>) = None,
        "discord.guild_member_role", "guild member role", Roles, None;
    RankRoles rank_roles: Ranks(Vec<(String, NonZeroU64)>) = Vec::new(),
        "discord.rank_roles", "rank roles", Roles, None;
    SyncNicknames sync_nicknames: Flag(bool) = false,
        "discord.sync_nicknames", "nickname sync", Roles, None;
    // Links guild members whose Hypixel profile names their Discord account.
    AutoLink auto_link: Flag(bool) = true,
        "discord.auto_link", "auto-link", Roles, None;
    Prefix command_prefix: Prefix(String) = DEFAULT_PREFIX.into(),
        "commands.prefix", "command prefix", Relay,
        short_form("Command prefix", "Prefix for commands in the game", 5);
    LinkEncoder link_encoder: Links(LinkEncoder) = LinkEncoder::Pridge,
        "relay.link_encoder", "link format", Relay, None;
    FilteredWords filtered_words: Words(Vec<String>) = Vec::new(),
        "relay.filtered_words", "filtered words", Relay,
        Some(Form {
            title: "Filtered words",
            label: "One word or phrase per line",
            long: true,
            max_length: 4000,
        });
    Notifications notifications: Flag(bool) = true,
        "guild_notifications.enabled", "guild notifications posts", Notifications, None;
    // Accepts join requests from linked players who are not banned.
    AutoAccept auto_accept: Flag(bool) = false,
        "joining.auto_accept", "auto-accept", Joining, None;
    // The SkyBlock level that auto-accept asks for. 0 asks for none.
    MinLevel min_level: Level(u16) = 0,
        "joining.min_level", "minimum SkyBlock level", Joining,
        short_form("Minimum SkyBlock level", "Level for auto-accept, 0 for none", 3);
    // The waitlist is open while it has a channel for its sign-up message.
    WaitlistChannel waitlist_channel: Channel(Option<NonZeroU64>) = None,
        "joining.waitlist_channel", "waitlist channel", Joining, None;
    // Sends the welcome message in guild chat when a player joins the guild.
    Welcome welcome: Flag(bool) = false,
        "joining.welcome", "welcome message", Joining, None;
    WelcomeTemplate welcome_template: Template(String) = "Welcome to the guild, {player}!".into(),
        "joining.welcome_template", "welcome template", Joining,
        Some(Form {
            title: "Welcome message",
            label: "{player} becomes the player's name",
            long: true,
            max_length: in_game::line_room(Chat::Guild) as u16,
        });
    // The longest inactivity notice that a member can set.
    MaxInactivity max_inactivity: Duration(Duration) = Duration::from_secs(30 * 86_400),
        "inactivity.max_duration", "longest inactivity notice", Members,
        short_form("Longest inactivity notice", "Duration, such as 30d or 2 weeks", 32);
    // Each officer's kicks, mutes, and bans in 24 hours, or None for no limit.
    KickLimit kick_limit: Limit(Option<u16>) = Some(10),
        "limits.kicks", "kick limit", Access,
        short_form("Kick limit", "Kicks a day for each officer, or off", 5);
    MuteLimit mute_limit: Limit(Option<u16>) = Some(20),
        "limits.mutes", "mute limit", Access,
        short_form("Mute limit", "Mutes a day for each officer, or off", 5);
    BanLimit ban_limit: Limit(Option<u16>) = Some(5),
        "limits.bans", "ban limit", Access,
        short_form("Ban limit", "Bans a day for each officer, or off", 5);
    // Whether an officer's kick, ban, or demotion waits for a second officer.
    KickApproval kick_approval: Flag(bool) = false,
        "approval.kick", "approval of kicks", Access, None;
    BanApproval ban_approval: Flag(bool) = false,
        "approval.ban", "approval of bans", Access, None;
    DemoteApproval demote_approval: Flag(bool) = false,
        "approval.demote", "approval of demotions", Access, None;
    // The stay conditions of the purge: at most this many days since the member was last seen,
    // at least this much guild experience in the last 7 days, and the days that a new member is
    // never on the list.
    PurgeLastSeen last_seen_days: Condition(Option<u32>) = None,
        "purge.last_seen_days", "last seen condition", Purge,
        short_form("Last seen condition", "Most days since last seen, or off", 10);
    PurgeExperience min_experience: Experience(Option<u32>) = None,
        "purge.min_experience", "guild experience condition", Purge,
        short_form("Guild experience condition", "Least guild experience in 7 days, or off", 10);
    PurgeNewMembers new_member_days: Condition(Option<u32>) = None,
        "purge.new_member_days", "new member protection", Purge,
        short_form("New member protection", "Days that a new member is protected, or off", 10);
    ProtectedRanks protected_ranks: RankList(Vec<String>) = Vec::new(),
        "purge.protected_ranks", "protected ranks", Purge, None;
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

    pub fn parse(self, text: &str) -> Result<SettingValue, String> {
        self.default_value().parse(text)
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

    pub fn role_sync(self) -> bool {
        matches!(
            self,
            Key::VerifiedRole | Key::GuildMemberRole | Key::RankRoles | Key::SyncNicknames
        )
    }
}

// A value in the store's text as the panel shows it, such as in the change history.
pub fn describe(key: Key, text: Option<&str>) -> String {
    key.read(text).describe()
}

impl Core {
    // The value in the store's text, or None for the default.
    pub(super) fn value(&self, key: Key) -> Option<String> {
        key.stored(&self.settings.get(key))
    }

    pub(super) fn source(&self, key: Key) -> &Source {
        self.settings
            .sources
            .iter()
            .find(|(source_key, _)| *source_key == key)
            .map_or(&Source::Default, |(_, source)| source)
    }

    pub(super) fn set_source(&mut self, key: Key, source: Source) {
        self.settings
            .sources
            .retain(|(source_key, _)| *source_key != key);
        self.settings.sources.push((key, source));
    }

    // The variable that sets this setting, which the panel then cannot change.
    pub(super) fn locked(&self, key: Key) -> Option<&str> {
        match self.source(key) {
            Source::Env { var } | Source::SecretFile { var, .. } => Some(var),
            Source::Default | Source::Discord => None,
        }
    }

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
            (Control::Set(_), SettingValue::ChannelOrGuild(_)) => {
                SettingValue::ChannelOrGuild(ids.first().copied())
            }
            (Control::Set(_), SettingValue::Role(_)) => SettingValue::Role(ids.first().copied()),
            (Control::Set(_), SettingValue::Roles(_)) => SettingValue::Roles(ids),
            (Control::Set(_), SettingValue::Links(_)) => key.parse(first)?,
            (Control::Text(_), _) if key.spec().form.is_some() => match key.parse(first)? {
                // The filtered words can make the welcome message longer in the game.
                SettingValue::Template(text) => SettingValue::Template(joining::welcome_template(
                    &text,
                    &self.settings.filtered_words,
                )?),
                value => value,
            },
            _ => return Err("This control does not change that setting.".into()),
        })
    }

    pub(super) fn form(&self, panel: NonZeroU64, key: Key) -> Option<PanelResponse> {
        let form = key.spec().form?;
        let value = self.settings.get(key);
        Some(PanelResponse::Form {
            id: Control::Text(key).id(panel),
            title: form.title.into(),
            fields: vec![FormField {
                label: form.label.into(),
                value: value.form_text(),
                long: form.long,
                max_length: form.max_length,
                required: !matches!(value, SettingValue::Words(_)),
            }],
        })
    }
}
