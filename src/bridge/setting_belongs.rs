use super::{Key, Settings};

// The switch or the pick-one setting that a setting belongs to. The panel draws the setting right
// under it, and the core reads the setting only while it applies.
pub(super) struct Belongs {
    pub(super) switch: Key,
    // Whether the setting applies, which it shows in the panel.
    applies: fn(&Settings, Key) -> bool,
}

impl Key {
    // Nickname exceptions, the minimum level, and the minimum coleweight place stay shown while their switch is off: nickname
    // sync and auto-accept act as soon as they turn on, so admins set these first. The Soopy
    // prefix does too, because the switch can't turn on while it is the command prefix.
    pub(super) fn belongs(self) -> Option<Belongs> {
        let (switch, applies): (Key, fn(&Settings, Key) -> bool) = match self {
            Key::MinLevel | Key::MaxColeweightPlace => (Key::AutoAccept, |_, _| true),
            Key::WelcomeTemplate => (Key::Welcome, |s, _| s.welcome()),
            Key::EightBallAnswers => (Key::FunCommands, |s, _| s.fun_commands()),
            Key::ColeweightLeaderboards => (Key::Coleweight, |s, _| s.coleweight()),
            Key::NicknameExemptRoles => (Key::SyncNicknames, |_, _| true),
            Key::DemoteLostPlace => (Key::AutoRanks, |s, _| s.auto_ranks()),
            Key::SoopyPrefix => (Key::SoopyCommands, |_, _| true),
            Key::ChipsPerHour | Key::DailyChips => (Key::Chips, |s, _| s.chips()),
            Key::CardHead
            | Key::PlayerPost
            | Key::ChatTime
            | Key::ChatHypixelRank
            | Key::ChatGuildRank
            | Key::ChatColor => (Key::ChatLook, |s, key| s.chat_shape().shows(key)),
            _ => return None,
        };
        Some(Belongs { switch, applies })
    }
}

impl Settings {
    pub(super) fn in_use(&self, key: Key) -> bool {
        key.belongs()
            .is_none_or(|belongs| (belongs.applies)(self, key))
    }
}
