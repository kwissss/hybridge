use std::time::{Duration, Instant};

use super::cards::escaped;
use super::chat_line::Rejection;
use super::{AccountState, Action, Core, GREEN, ONLINE_LINE, Part, PlayerUuid, RED, alert};

// A mute can end without a line in chat, so a bridge account that cannot speak
// writes the online line again after this long.
const SPEAK_CHECK_INTERVAL: Duration = Duration::from_secs(300);

// The bridge account's standing in Hypixel: its name, its guild, and whether it can speak there.
#[derive(Default)]
pub(super) struct BridgeAccount {
    name: Option<String>,
    // As the login gave it, so the player directory knows the account without Mojang.
    uuid: Option<PlayerUuid>,
    // Learned from the guild's own output, such as the online list.
    guild: Option<String>,
    // None until Hypixel shows how the bridge account stands.
    state: Option<AccountState>,
    next_speak_check: Option<Instant>,
    // The Microsoft login link while the account is not logged in.
    login_link: Option<String>,
    been_in_guild: bool,
    // The account's own join line came, and the account has not spoken in the guild since.
    joining: bool,
    // The bridge accepted an invitation on its own, and Hypixel has not shown since where the
    // account stands.
    accepting: bool,
}

impl BridgeAccount {
    pub(super) fn new(been_in_guild: bool) -> Self {
        Self {
            been_in_guild,
            ..Self::default()
        }
    }

    pub(super) fn been_in_guild(&self) -> bool {
        self.been_in_guild
    }

    pub(super) fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub(super) fn uuid(&self) -> Option<PlayerUuid> {
        self.uuid
    }

    pub(super) fn is(&self, uuid: PlayerUuid) -> bool {
        self.uuid == Some(uuid)
    }

    pub(super) fn logged_in(&mut self, name: String, uuid: PlayerUuid) {
        self.name = Some(name);
        self.uuid = Some(uuid);
        self.login_link = None;
    }

    pub(super) fn logged_out(&mut self) {
        self.name = None;
        self.uuid = None;
        self.login_link = None;
    }

    pub(super) fn prompted(&mut self, link: String) {
        self.login_link = Some(link);
    }

    pub(super) fn login_link(&self) -> Option<&str> {
        self.login_link.as_deref()
    }

    pub(super) fn guild(&self) -> Option<&str> {
        self.guild.as_deref()
    }

    // The guild's name stays after Hypixel says that the account is in no guild.
    pub(super) fn current_guild(&self) -> Option<&str> {
        match self.state {
            Some(AccountState::OutsideGuild) => None,
            _ => self.guild(),
        }
    }

    pub(super) fn found_guild(&mut self, name: String) {
        self.guild = Some(name);
    }

    // The name of an earlier guild would be wrong now. Hypixel shows one join to the guild,
    // and with the guild's name to the account, so only the first of them is new.
    fn joined(&mut self, guild: Option<String>) -> bool {
        let new = !self.joining;
        if new {
            self.guild = None;
            self.joining = true;
        }
        if self.guild.is_none() {
            self.guild = guild;
        }
        new
    }

    pub(super) fn invitation_accepted(&mut self) {
        self.accepting = true;
    }

    pub(super) fn join_in_progress(&self) -> bool {
        self.joining || self.accepting
    }

    pub(super) fn can_speak(&self) -> bool {
        !matches!(
            self.state,
            Some(AccountState::Muted | AccountState::OutsideGuild)
        )
    }

    pub(super) fn in_guild(&self) -> bool {
        matches!(
            self.state,
            Some(AccountState::Speaking | AccountState::Muted)
        )
    }

    pub(super) fn outside_guild(&self) -> bool {
        self.state == Some(AccountState::OutsideGuild)
    }

    // The bridge account's own line came back from the game.
    pub(super) fn spoke(&mut self, now: Instant) -> Vec<Action> {
        self.set(AccountState::Speaking, "", now)
    }

    // A repeat of the online line still shows that the account can speak.
    pub(super) fn rejected(
        &mut self,
        rejection: Rejection,
        online_line: bool,
        reply: &str,
        now: Instant,
    ) -> Vec<Action> {
        let state = match rejection {
            Rejection::Repeat if online_line => AccountState::Speaking,
            Rejection::Muted => AccountState::Muted,
            Rejection::OutsideGuild => AccountState::OutsideGuild,
            Rejection::Repeat | Rejection::Message | Rejection::GuildChatOff => return vec![],
        };
        self.set(state, reply, now)
    }

    // Hypixel told the account that it left its guild or was kicked from it.
    pub(super) fn left(&mut self, reply: &str, now: Instant) -> Vec<Action> {
        self.set(AccountState::OutsideGuild, reply, now)
    }

    // Whether the online line is due again, to see if a mute has ended.
    pub(super) fn speak_check_due(&mut self, now: Instant) -> bool {
        self.next_speak_check
            .take_if(|check| now >= *check)
            .is_some()
    }

    fn set(&mut self, state: AccountState, reply: &str, now: Instant) -> Vec<Action> {
        self.next_speak_check =
            (state != AccountState::Speaking).then(|| now + SPEAK_CHECK_INTERVAL);
        self.accepting = false;
        // A join that ends before the account spoke in the guild is over.
        if state == AccountState::OutsideGuild {
            self.joining = false;
        }
        let before = self.state.replace(state);
        if before == Some(state) {
            return vec![];
        }
        let mut actions = Vec::new();
        if self.in_guild() && !self.been_in_guild {
            self.been_in_guild = true;
            actions.push(Action::Save(Part::BeenInGuild(true)));
        }
        let joining = self.in_guild() && std::mem::take(&mut self.joining);
        // The first known state only sets the gauges; nothing changed for admins.
        if before.is_none() && state == AccountState::Speaking && !joining {
            actions.push(Action::SetAccountState(state));
            return actions;
        }
        let alert = match state {
            AccountState::Speaking if joining || before == Some(AccountState::OutsideGuild) => {
                // Without its own join line, the account's guild may be the one it left.
                let guild = match self.guild.as_deref().filter(|_| joining) {
                    Some(guild) => escaped(guild),
                    None => "a guild".into(),
                };
                alert(
                    format!(
                        "The bridge account joined {guild}. Discord messages reach the game now."
                    ),
                    GREEN,
                )
            }
            AccountState::Speaking => alert("The bridge account can speak again.".into(), GREEN),
            AccountState::Muted => alert(
                format!(
                    "The bridge account is muted, so Discord messages don't reach the game. Hypixel says: {reply}"
                ),
                RED,
            ),
            AccountState::OutsideGuild => alert(
                format!(
                    "The bridge account isn't in a guild, so Discord messages don't reach the game. Invite {} to your guild in the game, or run /join <guild>. Hypixel says: {reply}",
                    self.name.as_deref().unwrap_or("the bridge account")
                ),
                RED,
            ),
        };
        actions.extend([Action::alert(alert), Action::SetAccountState(state)]);
        actions
    }
}

impl Core {
    // The member list and the online line show the new guild at once, ahead of the next
    // retry and speak check.
    pub(super) fn account_joined(&mut self, guild: Option<String>) {
        if !self.bridge_account.joined(guild) {
            return;
        }
        self.member_list_joined();
        if !self.send_queue.contains(ONLINE_LINE) {
            self.send_queue.push(ONLINE_LINE);
        }
    }

    // A name from a chat line is the bridge account's when the player directory gives it the
    // account's UUID.
    pub(super) fn bridge_account_named(&self, player: &str) -> bool {
        self.uuid_of(player)
            .is_some_and(|uuid| self.bridge_account.is(uuid))
    }
}
