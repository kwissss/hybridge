// The two keys for the Hypixel API, and which of them reads what.
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::RED;
use super::discord_text::OutsideText;
use super::fetches::Fetch;
use super::log_entry::LogEntry;
use super::questions::Question;
use super::{Action, AlertKind, Block, Cause, Core, Mark, Settings};

// A failed answer is not kept, so without a pause each command would send another request that
// Hypixel refuses.
const REJECTED_PAUSE: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HypixelKey {
    // The key of a Personal or Production application, which reads every player.
    Application,
    // The key of the guild owner's Guild application, which reads only the guild and its members.
    Guild,
}

impl HypixelKey {
    pub const ALL: [HypixelKey; 2] = [HypixelKey::Application, HypixelKey::Guild];

    // In the metrics and the logs.
    pub fn name(self) -> &'static str {
        match self {
            HypixelKey::Application => "application",
            HypixelKey::Guild => "guild",
        }
    }

    // On Discord.
    pub(super) fn label(self) -> &'static str {
        match self {
            HypixelKey::Application => "API key",
            HypixelKey::Guild => "Guild key",
        }
    }

    // The answer to a lookup that fails because Hypixel rejected the key.
    pub(super) fn rejected_text(self) -> String {
        format!(
            "Hypixel refuses the bridge's {}. The person who hosts the bridge can replace it.",
            self.label()
        )
    }

    fn variable(self) -> &'static str {
        match self {
            HypixelKey::Application => "HYBRIDGE__HYPIXEL__API_KEY",
            HypixelKey::Guild => "HYBRIDGE__HYPIXEL__GUILD_KEY",
        }
    }

    fn replace_step(self) -> String {
        format!(
            "Set it as `{}` on the host. Restart Hybridge.",
            self.variable()
        )
    }

    // It takes Hypixel's reason plain and escapes it.
    pub(super) fn refused(self, reason: &str) -> Action {
        let new = match self {
            HypixelKey::Application => "Get a new key.",
            HypixelKey::Guild => "Ask the guild owner for a new Guild key.",
        };
        let entry = LogEntry::new(Mark::Error, "Hypixel key refused", RED)
            .fact(
                "Reason",
                format!(
                    "Hypixel refuses the {}, so lookups fail. Hypixel says: {}",
                    self.label(),
                    OutsideText::from(reason)
                ),
            )
            .fact("What to do", format!("{new} {}", self.replace_step()));
        Action::alert(AlertKind::ApiKeyRefused, entry)
    }

    // A small request that only shows whether Hypixel accepts the key.
    pub(super) fn check(self) -> Fetch {
        match self {
            HypixelKey::Application => Fetch::KeyCheck,
            HypixelKey::Guild => Fetch::GuildKeyCheck,
        }
    }

    pub(super) fn sends(self, fetch: Fetch) -> Action {
        match self {
            HypixelKey::Application => Action::Fetch(fetch),
            HypixelKey::Guild => Action::FetchWithGuildKey(fetch),
        }
    }
}

// Whether Hypixel accepts a key, as the last lookup with it showed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum KeyState {
    #[default]
    Unknown,
    Working,
    // It stays after the pause, until Hypixel accepts the key.
    Rejected {
        paused_until: Instant,
    },
}

impl KeyState {
    pub(super) fn rejected(now: Instant) -> Self {
        KeyState::Rejected {
            paused_until: now + REJECTED_PAUSE,
        }
    }

    pub(super) fn paused(self, now: Instant) -> bool {
        matches!(self, KeyState::Rejected { paused_until } if now < paused_until)
    }
}

// One of something for each key.
#[derive(Clone, Copy, Default)]
pub struct ByKey<T> {
    pub application: T,
    pub guild: T,
}

impl<T> ByKey<T> {
    pub fn map<U>(self, of: impl Fn(T) -> U) -> ByKey<U> {
        ByKey {
            application: of(self.application),
            guild: of(self.guild),
        }
    }

    pub fn of(&self, key: HypixelKey) -> &T {
        match key {
            HypixelKey::Application => &self.application,
            HypixelKey::Guild => &self.guild,
        }
    }

    pub fn of_mut(&mut self, key: HypixelKey) -> &mut T {
        match key {
            HypixelKey::Application => &mut self.application,
            HypixelKey::Guild => &mut self.guild,
        }
    }
}

impl Settings {
    pub fn lookups(&self) -> bool {
        self.has_key(HypixelKey::Application) || self.has_key(HypixelKey::Guild)
    }

    // Whether lookups can read a player outside the guild, which the Guild key does not.
    pub(super) fn reads_outside_guild(&self) -> bool {
        self.has_key(HypixelKey::Application)
    }
}

impl Core {
    // None when no key reads the answer, because the player, or a guild asked by its name, is
    // outside the guild and only the Guild key is set.
    pub(super) fn key_for(&self, question: &Question) -> Option<HypixelKey> {
        if matches!(question, Question::GuildByName(_)) {
            return self.outside_key();
        }
        match question.player() {
            Some(uuid) if !self.may_be_member(uuid) => self.outside_key(),
            _ => Some(self.member_key()),
        }
    }

    // For a question that can wait. None also while Hypixel's refusal of the player counts and no
    // other key works, because a request would only bring the same refusal.
    pub(super) fn key_after_refusal(
        &self,
        question: &Question,
        now: Instant,
    ) -> Option<HypixelKey> {
        let refused =
            (question.player()).is_some_and(|uuid| self.lookups.outside_refusals.counts(uuid, now));
        let other_works =
            (self.outside_key()).is_some_and(|key| !self.lookups.keys.of(key).paused(now));
        if refused && !other_works {
            return None;
        }
        self.key_for(question)
    }

    fn outside_key(&self) -> Option<HypixelKey> {
        (self.settings.reads_outside_guild()).then_some(HypixelKey::Application)
    }

    // The key that reads the guild and its members.
    fn member_key(&self) -> HypixelKey {
        if self.settings.has_key(HypixelKey::Guild) {
            HypixelKey::Guild
        } else {
            HypixelKey::Application
        }
    }

    // Hypixel refused the player of the question as outside the guild, which the member list did
    // not show yet.
    pub(super) fn ask_as_outside(
        &mut self,
        question: Question,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let outcomes = self
            .lookups
            .ask_again(question, self.outside_key(), cause, now);
        self.hypixel_outcomes(outcomes, now)
    }

    // Outside a guild, no key reads the guild of the bridge account, so the refusal says nothing
    // about the key.
    pub(super) fn mark_guild_key_elsewhere(&mut self) -> Option<Action> {
        if self.bridge_account.outside_guild()
            || std::mem::replace(&mut self.lookups.guild_key_elsewhere, true)
        {
            return None;
        }
        let entry = LogEntry::new(Mark::Error, "Guild key for another guild", RED)
            .fact(
                "Reason",
                "The Guild key is for another guild than the bridge account's, so the guild data is missing.",
            )
            .fact(
                "What to do",
                format!(
                    "Ask the guild owner for a Guild key of this guild. {}",
                    HypixelKey::Guild.replace_step()
                ),
            );
        Some(Action::alert(AlertKind::ApiKeyRefused, entry))
    }

    // The state of each key that is set, for the overview.
    pub(super) fn key_states(&self) -> String {
        let states: Vec<String> = (HypixelKey::ALL.into_iter())
            .filter(|key| self.settings.has_key(*key))
            .map(|key| format!("{}: {}", key.label(), self.key_status(key)))
            .collect();
        if states.is_empty() {
            return "Hypixel key: not set".into();
        }
        states.join(" · ")
    }

    pub(super) fn key_block(&self) -> Block {
        let mark = self.mark(Mark::PageHypixel);
        let mut text = String::new();
        for key in HypixelKey::ALL {
            text.push_str(&format!(
                "{mark}\u{2002}{}: **{}**\n",
                key.label(),
                self.key_status(key)
            ));
        }
        text.push_str("-# Set them with `HYBRIDGE__HYPIXEL__API_KEY` and `HYBRIDGE__HYPIXEL__GUILD_KEY` on the host, then restart. They never go through Discord.");
        if self.settings.lookups() && !self.settings.has_key(HypixelKey::Guild) {
            text.push_str("\n-# Hypixel asks the guild owner to make a Guild key for the guild.");
        }
        Block::Text(text)
    }

    fn key_status(&self, key: HypixelKey) -> &'static str {
        if !self.settings.has_key(key) {
            return "not set";
        }
        match self.lookups.keys.of(key) {
            KeyState::Rejected { .. } => "rejected by Hypixel",
            _ if key == HypixelKey::Guild && self.lookups.guild_key_elsewhere => {
                "for another guild than the bridge account's"
            }
            KeyState::Unknown if self.lookups.checks_key(key) => "set, checking it with Hypixel",
            KeyState::Unknown => "set, but Hypixel didn't answer the check",
            KeyState::Working => "working",
        }
    }

    pub(super) fn check_keys(&mut self, now: Instant) -> Vec<Action> {
        self.check_keys_where(|_| true, &Cause::KeyCheckAtStart, now)
    }

    // A key that failed to answer before gets another check when staff look.
    pub(super) fn check_unknown_keys(&mut self, staff: NonZeroU64, now: Instant) -> Vec<Action> {
        let unknown = |state| state == KeyState::Unknown;
        self.check_keys_where(unknown, &Cause::KeyCheck(staff), now)
    }

    fn check_keys_where(
        &mut self,
        wanted: impl Fn(KeyState) -> bool,
        cause: &Cause,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for key in HypixelKey::ALL {
            if self.settings.has_key(key) && wanted(*self.lookups.keys.of(key)) {
                let outcomes = self.lookups.check_key(key, cause.clone());
                actions.extend(self.hypixel_outcomes(outcomes, now));
            }
        }
        actions
    }
}
