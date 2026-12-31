use std::time::{Duration, Instant};

use super::chat_line::Invitation;
use super::commands::accept::ACCEPT;
use super::commands::guild;
use super::commands::invitation::invitation_alert;
use super::discord_text::OutsideText;
use super::guild_ranks::GUILD_MASTER;
use super::member_list::ListWanted;
use super::rejections::Rejection;
use super::{AccountState, Action, AlertKind, Core, GREEN, Part, PlayerUuid, RED, YELLOW, alert};

// A mute can end without a line in chat, so a muted bridge account writes the online line
// again after this long, and one outside a guild reads the member list again.
const SPEAK_CHECK_INTERVAL: Duration = Duration::from_secs(300);

// A toggle goes ahead of the lines that wait, so one that does not help must not go again and
// again. After this many in a row, the next one waits for the next speak check.
const TOGGLES_IN_A_ROW: u8 = 2;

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

// The bridge account's standing in Hypixel: its name, whether it is in a guild, and whether it can
// speak there.
#[derive(Default)]
pub(super) struct BridgeAccount {
    name: Option<OutsideText>,
    // As the login gave it, so the player directory knows the account without Mojang.
    uuid: Option<PlayerUuid>,
    // From the member list. None until Hypixel shows it after a start.
    in_guild: Option<bool>,
    // Hypixel's refusal of the account's own line while a mute lasts.
    mute: Option<OutsideText>,
    next_speak_check: Option<Instant>,
    // The toggles in a row that did not help yet.
    toggles: u8,
    // The Microsoft login link while the account is not logged in.
    login_link: Option<String>,
    been_in_guild: bool,
    // The account's own join line came, and the member list has not shown it in the guild since.
    joining: bool,
    // The bridge accepted an invitation on its own, and Hypixel has not shown since where the
    // account stands.
    accepting: bool,
    // The leaves and kicks of the account since the start. A list that the bridge asked for before
    // one can come after it and still show the old guild.
    leaves: u32,
    // Of the last member list with a rank for the account: the account, its guild, and whether it
    // was the Guild Master there.
    listed_rank: Option<(PlayerUuid, Option<OutsideText>, bool)>,
}

impl BridgeAccount {
    pub(super) fn new(been_in_guild: bool) -> Self {
        Self {
            been_in_guild,
            ..Self::default()
        }
    }

    pub(super) fn leaves(&self) -> u32 {
        self.leaves
    }

    pub(super) fn been_in_guild(&self) -> bool {
        self.been_in_guild
    }

    pub(super) fn name(&self) -> Option<&OutsideText> {
        self.name.as_ref()
    }

    pub(super) fn uuid(&self) -> Option<PlayerUuid> {
        self.uuid
    }

    pub(super) fn is(&self, uuid: PlayerUuid) -> bool {
        self.uuid == Some(uuid)
    }

    pub(super) fn logged_in(&mut self, name: String, uuid: PlayerUuid) {
        self.name = Some(name.into());
        self.uuid = Some(uuid);
        self.login_link = None;
    }

    pub(super) fn connected(&mut self) {
        self.toggles = 0;
    }

    pub(super) fn login_failed(&mut self) {
        self.login_link = None;
    }

    pub(super) fn logged_out(&mut self) {
        self.name = None;
        self.uuid = None;
        self.login_link = None;
        // The next account can be another one. The gauges get its state once Hypixel shows it.
        self.mute = None;
        // Outside a guild, the old guild's name is still stored and must not show again.
        if !self.outside_guild() {
            self.in_guild = None;
            self.next_speak_check = None;
        }
    }

    pub(super) fn prompted(&mut self, link: String) {
        self.login_link = Some(link);
    }

    pub(super) fn login_link(&self) -> Option<&str> {
        self.login_link.as_deref()
    }

    // Hypixel shows one join to the guild, and with the guild's name to the account, so only
    // the first of them is new.
    fn joined(&mut self) -> bool {
        !std::mem::replace(&mut self.joining, true)
    }

    // Hypixel reads /guild accept as a join request inside a guild and as an invitation
    // outside one, so an accept runs only where the game reads it as meant. While Hypixel has
    // not shown where the account stands, no accept can tell.
    pub(super) fn may_accept(&self, meant: Accept) -> Result<(), &'static str> {
        match (self.in_guild, meant) {
            (None, _) => Err(NOT_KNOWN),
            (Some(false), Accept::JoinRequest) => Err(NO_JOIN_REQUESTS),
            (Some(false), Accept::Invitation) => Ok(()),
            (Some(true), Accept::JoinRequest) => Ok(()),
            (Some(true), Accept::Invitation) => Err(ALREADY_IN_GUILD),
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
        self.in_guild != Some(false)
    }

    pub(super) fn outside_guild(&self) -> bool {
        self.in_guild == Some(false)
    }

    // Outside a guild the run would fail and use up the day, so it waits until Hypixel shows
    // that the account is in one.
    pub(super) fn may_run_ranks(&self) -> bool {
        self.name.is_some() && self.in_guild()
    }

    // While the standing is not known yet, the account tries, and a rejection shows a mute.
    pub(super) fn can_speak(&self) -> bool {
        self.mute.is_none() && self.in_guild != Some(false)
    }

    pub(super) fn in_guild(&self) -> bool {
        self.in_guild == Some(true)
    }

    // A mute shows before the member list does.
    pub(super) fn state(&self) -> Option<AccountState> {
        match (self.in_guild, &self.mute) {
            (Some(false), _) => Some(AccountState::OutsideGuild),
            (_, Some(_)) => Some(AccountState::Muted),
            (Some(true), None) => Some(AccountState::Speaking),
            (None, None) => None,
        }
    }

    fn may_toggle(&mut self, now: Instant) -> bool {
        if self.toggles == TOGGLES_IN_A_ROW {
            self.next_speak_check
                .get_or_insert(now + SPEAK_CHECK_INTERVAL);
            return false;
        }
        self.toggles += 1;
        true
    }

    // Due every interval while the account is muted or outside a guild, or while its guild chat
    // stays off, whatever the checks showed, as a repeat refusal of the online line shows nothing.
    fn speak_check_due(&mut self, now: Instant) -> bool {
        let due = self.next_speak_check.is_some_and(|check| now >= check);
        if due {
            self.next_speak_check = Some(now + SPEAK_CHECK_INTERVAL);
            self.toggles = 0;
        }
        due
    }

    // The member list, its refusal, or Hypixel's line about a leave or a kick showed whether the
    // account is in a guild.
    fn listed(
        &mut self,
        in_guild: bool,
        reply: &OutsideText,
        guild: Option<&OutsideText>,
        now: Instant,
    ) -> Vec<Action> {
        let before = self.state();
        self.in_guild = Some(in_guild);
        self.accepting = false;
        // A join that ends before the member list showed the account in the guild is over.
        if !in_guild {
            self.joining = false;
        }
        self.changed(before, reply, guild, now)
    }

    // The account's own line came back, or Hypixel refused it for a mute.
    fn spoke(
        &mut self,
        mute: Option<OutsideText>,
        guild: Option<&OutsideText>,
        now: Instant,
    ) -> Vec<Action> {
        let before = self.state();
        self.mute = mute;
        self.toggles = 0;
        self.changed(before, &OutsideText::default(), guild, now)
    }

    fn changed(
        &mut self,
        before: Option<AccountState>,
        reply: &OutsideText,
        guild: Option<&OutsideText>,
        now: Instant,
    ) -> Vec<Action> {
        if self.mute.is_some() || self.in_guild == Some(false) || self.toggles == TOGGLES_IN_A_ROW {
            self.next_speak_check
                .get_or_insert(now + SPEAK_CHECK_INTERVAL);
        } else {
            self.next_speak_check = None;
        }
        let mut actions = Vec::new();
        if self.in_guild() && !self.been_in_guild {
            self.been_in_guild = true;
            actions.push(Action::Save(Part::BeenInGuild(true)));
        }
        let Some(state) = self.state().filter(|&state| before != Some(state)) else {
            return actions;
        };
        let joining = self.in_guild() && std::mem::take(&mut self.joining);
        // The first known state only sets the gauges; nothing changed for admins.
        if before.is_none() && state == AccountState::Speaking && !joining {
            actions.push(Action::SetAccountState(state));
            return actions;
        }
        let (kind, alert) = match state {
            AccountState::Speaking if joining || before == Some(AccountState::OutsideGuild) => {
                // Without its own join line, the account's guild may be the one it left.
                let guild = match guild.filter(|_| joining) {
                    Some(guild) => guild.to_string(),
                    None => "a guild".into(),
                };
                let text = format!(
                    "The bridge account joined {guild}. Discord messages reach the game now."
                );
                (AlertKind::AccountJoined, alert(text, GREEN))
            }
            AccountState::Speaking => (
                AlertKind::Speaking,
                alert("The bridge account can speak again.".into(), GREEN),
            ),
            AccountState::Muted => (
                AlertKind::Muted,
                alert(
                    format!(
                        "The bridge account is muted, so Discord messages don't reach the game. Hypixel says: {}",
                        self.mute.clone().unwrap_or_default()
                    ),
                    RED,
                ),
            ),
            AccountState::OutsideGuild => (
                AlertKind::OutsideGuild,
                alert(
                    format!(
                        "The bridge account isn't in a guild, so Discord messages don't reach the game. Invite {} to your guild in the game, or run /join <guild>. Hypixel says: {reply}",
                        self.name
                            .as_ref()
                            .map_or("the bridge account".into(), OutsideText::to_string)
                    ),
                    RED,
                ),
            ),
        };
        actions.extend([Action::alert(kind, alert), Action::SetAccountState(state)]);
        actions
    }
}

impl Core {
    // The bridge account's own line came back from the game.
    pub(super) fn account_spoke(&mut self, now: Instant) -> Vec<Action> {
        let guild = self.shown_guild.name();
        self.bridge_account.spoke(None, guild, now)
    }

    // Only the member list shows whether the account is in a guild, so a line refused outside a
    // guild reads it.
    pub(super) fn account_rejected(
        &mut self,
        rejection: Rejection,
        reply: &str,
        now: Instant,
    ) -> Vec<Action> {
        match rejection {
            Rejection::Muted => {
                let guild = self.shown_guild.name();
                self.bridge_account.spoke(Some(reply.into()), guild, now)
            }
            Rejection::OutsideGuild => {
                self.want_member_list(ListWanted::Fresh, now);
                vec![]
            }
            // A second toggle would turn guild chat off again. The online line that waits shows
            // whether the first one helped.
            Rejection::GuildChatOff
                if self.send_queue.probe_waits_first() || !self.bridge_account.may_toggle(now) =>
            {
                vec![]
            }
            // The bridge reads and writes guild chat, so it turns guild chat on again, and the
            // online line after it shows whether it can speak.
            Rejection::GuildChatOff => {
                self.send_queue.push_toggle_first();
                vec![Action::alert(
                    AlertKind::GuildChatTurnedOn,
                    alert(
                        "Guild chat was turned off for the bridge account, so Hybridge turned it on again.".into(),
                        YELLOW,
                    ),
                )]
            }
            // A repeat, a blocked message, or a refusal for speed says nothing about the account.
            _ => vec![],
        }
    }

    // The member list's answer, or Hypixel's refusal of it outside a guild.
    pub(super) fn account_listed(
        &mut self,
        in_guild: bool,
        reply: &OutsideText,
        now: Instant,
    ) -> Vec<Action> {
        if !in_guild {
            self.account_outside();
        }
        let guild = self.shown_guild.name();
        let actions = self.bridge_account.listed(in_guild, reply, guild, now);
        self.send_reads_due();
        actions
    }

    // The first list of a guild gives no alert, because in some guilds the account is the Guild
    // Master on purpose. A guild can get a new name, but a guild that the account just made or
    // joined does not have the members of the old one.
    pub(super) fn guild_master_listed(&mut self, others_stayed: bool) -> Option<Action> {
        let uuid = self.bridge_account.uuid?;
        let master = *self.listed_rank(uuid)? == GUILD_MASTER.into();
        let guild = self.shown_guild.name().cloned();
        let shown = (uuid, guild.clone(), master);
        let before = self.bridge_account.listed_rank.replace(shown);
        let given = before.is_some_and(|(account, name, was_master)| {
            account == uuid && !was_master && (name == guild || others_stayed)
        });
        (master && given).then(|| {
            let text = "The bridge account is now the Guild Master. Whoever controls the account \
                        controls the guild. Give the rank to a player you trust.";
            Action::alert(AlertKind::GuildMaster, alert(text.into(), RED))
        })
    }

    // The member list shows the new guild at once, and the online line greets it, ahead of the
    // next retry and speak check and of the waiting messages. Each goes in first, so the member
    // list goes in last to come before the online line. The daily rank run starts on a tick once
    // the member list shows the account in the guild.
    pub(super) fn account_joined(&mut self, guild: Option<String>) {
        let new = self.bridge_account.joined();
        self.shown_guild.joined(new, guild);
        if new {
            self.probe(Probe::First);
            self.member_list_joined();
        }
    }

    // Hypixel told the account that it left its guild or was kicked from it. The old guild's
    // member list stays until the next join, because without it role sync would take the guild
    // roles from every member.
    pub(super) fn account_left(&mut self, reply: OutsideText, now: Instant) -> Vec<Action> {
        self.bridge_account.leaves += 1;
        self.account_outside();
        let guild = self.shown_guild.name();
        self.bridge_account.listed(false, &reply, guild, now)
    }

    fn account_outside(&mut self) {
        self.bridge_account.listed_rank = None;
        self.lookups.guild_key_elsewhere = false;
        self.join_links.wait_for_list();
    }

    // An invitation of the account, or the invitations that came while it was offline.
    pub(super) fn account_invited(&mut self, invitations: &[Invitation]) -> Vec<Action> {
        let mut actions = Vec::new();
        for invitation in invitations {
            let Invitation { inviter, guild, .. } = invitation;
            let line = self.guild_line(&ACCEPT, &invitation.accept_as, None, "");
            let Ok(line) = line else {
                continue;
            };
            match self.bridge_account.invited() {
                Invited::Ignore => {}
                Invited::AskAdmins => actions.push(invitation_alert(invitation)),
                Invited::Accept => {
                    self.bridge_account.accepting = true;
                    self.send_queue.push(guild::of(&ACCEPT).kind, line);
                    let text = format!(
                        "The bridge account accepts {}'s invitation to join {}.",
                        inviter, guild
                    );
                    actions.push(Action::alert(
                        AlertKind::InvitationAccepted,
                        alert(text, YELLOW),
                    ));
                }
            }
        }
        actions
    }

    pub(super) fn speak_check_tick(&mut self, now: Instant) {
        if self.connections.minecraft() && self.bridge_account.speak_check_due(now) {
            if self.bridge_account.outside_guild() {
                self.want_member_list(ListWanted::Fresh, now);
            } else {
                self.probe(Probe::Last);
            }
        }
    }

    // Hypixel answers the online line with the account's own line or a rejection, so it shows
    // whether the account can speak after the lines before it. One that waits in that place is
    // enough. A guild command, such as the member list read, can wait ahead of the first one.
    pub(super) fn probe(&mut self, place: Probe) {
        match place {
            Probe::First if !self.send_queue.probe_waits_first() => {
                self.send_queue.push_probe_first();
            }
            Probe::Last if !self.send_queue.probe_waits_last() => self.send_queue.push_probe(),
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
