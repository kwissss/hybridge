use std::time::{Duration, Instant};

use super::cards::escaped;
use super::chat_line::{Invitation, Rejection};
use super::commands::guild;
use super::commands::moderation::invitation_alert;
use super::directory::valid_player_name;
use super::{AccountState, Action, Core, GREEN, ONLINE_LINE, Part, PlayerUuid, RED, YELLOW, alert};

// A mute can end without a line in chat, so a bridge account that cannot speak
// writes the online line again after this long.
const SPEAK_CHECK_INTERVAL: Duration = Duration::from_secs(300);

const NOT_KNOWN: &str =
    "Hybridge doesn't know yet if the bridge account is in a guild. Try again in a minute.";
const NO_JOIN_REQUESTS: &str =
    "The bridge account isn't in a guild, so there's no join request to accept.";
const ALREADY_IN_GUILD: &str = "The bridge account is already in a guild. Run /leave first.";

// What a /guild accept is meant to accept.
pub(super) enum Accept {
    JoinRequest,
    Invitation,
}

enum Invited {
    Ignore,
    AskAdmins,
    Accept,
}

// Where the online line goes in the send queue.
pub(super) enum Probe {
    First,
    Last,
}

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

    // Hypixel reads /guild accept as a join request inside a guild and as an invitation
    // outside one, so an accept runs only where the game reads it as meant. While Hypixel has
    // not shown where the account stands, no accept can tell.
    pub(super) fn may_accept(&self, meant: Accept) -> Result<(), &'static str> {
        match (self.state, meant) {
            (None, _) => Err(NOT_KNOWN),
            (Some(AccountState::OutsideGuild), Accept::JoinRequest) => Err(NO_JOIN_REQUESTS),
            (Some(AccountState::OutsideGuild), Accept::Invitation) => Ok(()),
            (Some(_), Accept::JoinRequest) => Ok(()),
            (Some(_), Accept::Invitation) => Err(ALREADY_IN_GUILD),
        }
    }

    // Any player can invite the bridge account, so only an account that was never in a guild
    // takes the first invitation at once, for the setup. /leave undoes a wrong one. During that
    // join, Hypixel could read another accept as accepting a join request.
    fn invited(&self) -> Invited {
        if self.in_guild() {
            Invited::Ignore
        } else if self.been_in_guild || self.joining || self.accepting {
            Invited::AskAdmins
        } else {
            Invited::Accept
        }
    }

    // Hypixel refuses the member list outside a guild. While the standing is not known yet,
    // the list is tried, and a refusal shows the standing.
    pub(super) fn may_read_member_list(&self) -> bool {
        self.state != Some(AccountState::OutsideGuild)
    }

    pub(super) fn outside_guild(&self) -> bool {
        self.state == Some(AccountState::OutsideGuild)
    }

    // Outside a guild the run would fail and use up the day, so it waits until Hypixel shows
    // that the account is in one.
    pub(super) fn may_run_ranks(&self) -> bool {
        self.name.is_some() && self.in_guild()
    }

    // While the standing is not known yet, the account tries, and a rejection shows it.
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

    // Whether the online line is due again, to see if a mute has ended.
    fn speak_check_due(&mut self, now: Instant) -> bool {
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
    // The bridge account's own line came back from the game.
    pub(super) fn account_spoke(&mut self, now: Instant) -> Vec<Action> {
        let actions = self.bridge_account.set(AccountState::Speaking, "", now);
        self.read_permissions_if_due();
        actions
    }

    // A repeat of the online line still shows that the account can speak.
    pub(super) fn account_rejected(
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
            // The bridge reads and writes guild chat, so it turns guild chat on again, and the
            // online line after it shows whether it can speak.
            Rejection::GuildChatOff => {
                self.send_queue.push("g toggle");
                self.probe(Probe::Last);
                return vec![Action::alert(alert(
                    "Guild chat was turned off for the bridge account, so Hybridge turned it on again.".into(),
                    YELLOW,
                ))];
            }
            Rejection::Repeat | Rejection::Message => return vec![],
        };
        let actions = self.bridge_account.set(state, reply, now);
        self.read_permissions_if_due();
        actions
    }

    // The member list and the online line show the new guild at once, ahead of the next retry
    // and speak check and of the waiting messages. Each goes in first, so the member list goes
    // in last to come before the online line. The daily rank run starts on a tick once Hypixel
    // shows the account in the guild.
    pub(super) fn account_joined(&mut self, guild: Option<String>) {
        if self.bridge_account.joined(guild) {
            self.probe(Probe::First);
            self.member_list_joined();
            self.read_permissions_once_in_guild();
        }
    }

    // Hypixel told the account that it left its guild or was kicked from it. The alert is the
    // only reaction: the old guild's member list stays until the next join, because without it
    // role sync would take the guild roles from every member.
    pub(super) fn account_left(&mut self, reply: &str, now: Instant) -> Vec<Action> {
        self.bridge_account
            .set(AccountState::OutsideGuild, reply, now)
    }

    // An invitation of the account, or the invitations that came while it was offline.
    pub(super) fn account_invited(&mut self, invitations: &[Invitation]) -> Vec<Action> {
        let mut actions = Vec::new();
        for invitation in invitations {
            let Invitation { inviter, guild, .. } = invitation;
            if !valid_player_name(&invitation.accept_as) {
                continue;
            }
            match self.bridge_account.invited() {
                Invited::Ignore => {}
                Invited::AskAdmins => actions.push(invitation_alert(invitation)),
                Invited::Accept => {
                    self.bridge_account.accepting = true;
                    let line = self.guild_line(&guild::ACCEPT, &invitation.accept_as, "");
                    self.send_queue.push(line);
                    // The online line right after shows at once whether the account joined.
                    self.probe(Probe::Last);
                    actions.push(Action::alert(alert(
                        format!(
                            "The bridge account accepts {}'s invitation to join {}.",
                            escaped(inviter),
                            escaped(guild)
                        ),
                        YELLOW,
                    )));
                }
            }
        }
        actions
    }

    pub(super) fn speak_check_tick(&mut self, now: Instant) {
        if self.connections.minecraft() && self.bridge_account.speak_check_due(now) {
            self.probe(Probe::Last);
        }
    }

    // Hypixel answers the online line with the account's own line or a rejection, so it shows
    // where the account stands after the lines before it. One that waits in that place is
    // enough.
    pub(super) fn probe(&mut self, place: Probe) {
        match place {
            Probe::First if self.send_queue.first() != Some(ONLINE_LINE) => {
                self.send_queue.push_first(&[ONLINE_LINE]);
            }
            Probe::Last if self.send_queue.last() != Some(ONLINE_LINE) => {
                self.send_queue.push(ONLINE_LINE);
            }
            Probe::First | Probe::Last => {}
        }
    }

    // A name from a chat line is the bridge account's when the player directory gives it the
    // account's UUID.
    pub(super) fn bridge_account_named(&self, player: &str) -> bool {
        self.uuid_of(player)
            .is_some_and(|uuid| self.bridge_account.is(uuid))
    }
}
