use std::time::{Instant, SystemTime};

use super::audit_entries::OwnAudited;
use super::bans::Ban;
use super::cards::{RED, YELLOW, alert};
use super::commands::Definition;
use super::commands::guild::{ACCEPT, KICK};
use super::directory::{Player, Unknown, Waiting};
use super::disabled::{Feature, WHO_GRANTS_IT};
use super::discord_text::OutsideText;
use super::in_game::GameLine;
use super::join_cards::{JoinCheck, Progress};
use super::lookups::{Asking, Question};
use super::runner::{EntryCommand, Outcome};
use super::{Action, AlertKind, Chat, Core, PlayerUuid};

// The placeholder in the welcome template for the name of the player who joined.
pub const PLAYER: &str = "{player}";

// A Minecraft name has at most 16 characters.
const LONGEST_NAME: &str = "WWWWWWWWWWWWWWWW";

// The template as an admin wrote it, or why it cannot be one line of guild chat.
pub(super) fn welcome_template(text: &str, filtered_words: &[String]) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(format!(
            "Write the welcome message, with {PLAYER} for the player's name."
        ));
    }
    let length = GameLine::chat_text_length(&text.replace(PLAYER, LONGEST_NAME), filtered_words);
    let room = GameLine::room(Chat::Guild.chat_prefix());
    if length > room {
        return Err(format!(
            "The welcome message is too long for one line of guild chat. It fits {room} characters with a 16-character name, and this one has {length}. Letters such as é count as more than one."
        ));
    }
    Ok(text.into())
}

#[derive(Default)]
pub struct Joining {
    pub(super) finding: Waiting<JoinFinding>,
    // The progress whose SkyBlock level auto-accept checks, with the player's name.
    pub(super) asking: Asking<String>,
}

pub(super) enum JoinFinding {
    // A join request, which a banned player makes without an Accept button.
    Request,
}

impl Core {
    // Bans, offers, links, and departures go by UUID.
    pub(super) fn join_requested(&mut self, player: &str, now: Instant) -> Vec<Action> {
        self.joining.finding.push(player, JoinFinding::Request);
        self.find_uuid(player, now)
    }

    // Hypixel lets a player in without the bridge, such as through an officer's invite. Without
    // bans and offers nothing can stop the welcome, so it goes before the lookup. Returns
    // whether the join needs no check after the lookup.
    pub(super) fn guild_joined(&mut self, player: &str) -> bool {
        let at_once = self.bans.all().is_empty() && !self.offers_hold_slots();
        if at_once {
            self.welcome(player);
        }
        at_once
    }

    // A banned player must leave, and the join ends an offer and gives the join date.
    pub(super) fn guild_join_found(
        &mut self,
        found: Result<Player, Unknown>,
        joined: SystemTime,
        welcomed: bool,
        now: Instant,
    ) -> Vec<Action> {
        match (welcomed, found) {
            (false, found) => self.join_checked(found, joined, now),
            (true, Ok(player)) => self.joined_by_uuid(player.uuid, joined, now),
            (true, Err(_)) => vec![],
        }
    }

    // The join ends the player's offer and join request, and gives the join date.
    fn joined_by_uuid(
        &mut self,
        uuid: PlayerUuid,
        joined: SystemTime,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = self.offer_joined(uuid, now);
        actions.extend(self.join_request_joined(uuid));
        actions.extend(self.joined_on(uuid, joined));
        actions.extend(self.auto_ranks_joined(uuid, now));
        actions
    }

    fn welcome(&mut self, player: &str) {
        if self.settings.welcome() && !self.bridge_account_named(player) {
            let text = self.settings.welcome_template().replace(PLAYER, player);
            self.answer_in_game(Some(Chat::Guild), text);
        }
    }

    // A failed check leaves the decision to the officers, with the reason.
    pub(super) fn join_request_checked(
        &mut self,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        // Without the UUID, the ban, link, offer, and level cannot be checked.
        let Player { uuid, name } = match found {
            Ok(player) => player,
            Err(unknown) => {
                let text = unknown.text().plain().to_string();
                let ban = match self.bans.all().is_empty() {
                    true => Ok(None),
                    false => Err(text.clone()),
                };
                let check = JoinCheck {
                    uuid: None,
                    ban,
                    note: String::new(),
                };
                let progress = self.settings.lookups().then_some(Err(text));
                return self.join_request(&unknown.name, check, progress, now);
            }
        };
        if let Some(ban) = self.bans.of(uuid) {
            let check = JoinCheck {
                uuid: Some(uuid),
                ban: Ok(Some(ban.reason.clone())),
                note: String::new(),
            };
            return self.join_request(name.plain(), check, None, now);
        }
        self.join_unbanned(name.plain(), uuid, now)
    }

    fn join_checked(
        &mut self,
        found: Result<Player, Unknown>,
        joined: SystemTime,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        if let Ok(player) = &found {
            actions.extend(self.joined_by_uuid(player.uuid, joined, now));
        }
        let (player, ban) = match found {
            Ok(Player { uuid, name }) => (name.plain().to_string(), self.bans.of(uuid).cloned()),
            // Only the offer needed the UUID.
            Err(unknown) if self.bans.all().is_empty() => (unknown.name, None),
            Err(unknown) => {
                let player = &unknown.name;
                let text = unknown.text();
                let text = format!(
                    "Hybridge could not check whether {} is banned. {text}",
                    OutsideText::from(player)
                );
                actions.push(Action::alert(
                    AlertKind::BanCheckFailed,
                    alert(text, YELLOW),
                ));
                (unknown.name, None)
            }
        };
        let player = player.as_str();
        let Some(ban) = ban else {
            self.welcome(player);
            return actions;
        };
        actions.extend(self.kick_banned(player, &ban, BannedSeen::Joined, now));
        actions
    }

    // A member list can show a banned player who joined while the bridge was offline.
    pub(super) fn banned_listed(&mut self, uuids: &[PlayerUuid], now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for uuid in uuids {
            if let Some(ban) = self.bans.of(*uuid).cloned()
                && !ban.left_to_officer
            {
                let player = self.shown_name(uuid).plain().to_string();
                actions.extend(self.kick_banned(&player, &ban, BannedSeen::Listed, now));
            }
        }
        actions
    }

    fn kick_banned(
        &mut self,
        player: &str,
        ban: &Ban,
        seen: BannedSeen,
        now: Instant,
    ) -> Vec<Action> {
        let seen = match seen {
            BannedSeen::Joined => "joined the guild",
            BannedSeen::Listed => "is in the guild",
        };
        if !self.can_run(Feature::BanKicks) {
            let text = format!(
                "{} {seen} but is banned. Hybridge can't kick them until the bridge account's rank has the Kick Members permission. {WHO_GRANTS_IT}",
                OutsideText::from(player)
            );
            return vec![Action::alert(
                AlertKind::BannedJoinNotKicked,
                alert(text, RED),
            )];
        }
        if !self.bans.kicking.insert(ban.uuid) {
            return vec![];
        }
        let line = self.cut_kick_line(player, &ban.reason);
        let kick = OwnAudited {
            definition: &KICK,
            titles: (KICK.title, "Member kicked"),
            player: player.into(),
            uuid: Some(ban.uuid),
            reason: format!("Banned: {}", OutsideText::from(&ban.reason)),
        };
        let mut actions = self.run_or_fail(line, BannedKick(kick), now);
        let text = format!(
            "{} {seen} but is banned, so Hybridge kicks them. Reason: {}",
            OutsideText::from(player),
            OutsideText::from(&ban.reason)
        );
        actions.push(Action::alert(AlertKind::BannedJoinKicked, alert(text, RED)));
        actions
    }

    // The ban check came first, so the player is not banned.
    fn join_unbanned(&mut self, player: &str, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        // The waitlist already let the offer holder in, so auto-accept need not be on.
        if self.holds_offer(uuid) {
            let reason = "Holds an offer from the waitlist.".into();
            return self.accept_on_own(player, uuid, reason, now);
        }
        let waitlist_first = !self.queued_members().is_empty() || self.offers_hold_slots();
        // Nobody skips the line by accident, so the officers see where the player stands.
        if (self.waitlist_open() && waitlist_first)
            || !self.settings.auto_accept()
            || !self.can_run(Feature::AutoAccept)
        {
            return self.join_request(player, JoinCheck::unbanned(uuid, ""), None, now);
        }
        if self.settings.min_level() == 0 || self.link_of_uuid(uuid).is_none() {
            return self.auto_accept(player, uuid, None, now);
        }
        if !self.settings.lookups() {
            return self.not_taken(
                player,
                uuid,
                "there's no Hypixel API key to check the SkyBlock level",
                None,
                now,
            );
        }
        self.joining.asking.push(uuid, player.into());
        self.ask_hypixel(Question::Profile(uuid), now)
    }

    pub(super) fn join_progress_found(
        &mut self,
        player: &str,
        uuid: PlayerUuid,
        progress: Result<Progress, String>,
        now: Instant,
    ) -> Vec<Action> {
        match progress {
            Ok(progress) => self.auto_accept(player, uuid, Some(progress), now),
            Err(text) => {
                let why = "Hybridge couldn't check the SkyBlock level";
                self.not_taken(player, uuid, why, Some(Err(text)), now)
            }
        }
    }

    // The progress is None when no minimum applies.
    fn auto_accept(
        &mut self,
        player: &str,
        uuid: PlayerUuid,
        progress: Option<Progress>,
        now: Instant,
    ) -> Vec<Action> {
        let Some(member) = self.link_of_uuid(uuid).map(|link| link.discord) else {
            let why = "they have no linked Discord account";
            return self.not_taken(player, uuid, why, progress.map(Ok), now);
        };
        let min = self.settings.min_level();
        let reason = match progress {
            Some(progress) if progress.level < u64::from(min) => {
                let level = progress.level;
                let why = format!("their SkyBlock level is {level}, below the minimum of {min}");
                return self.not_taken(player, uuid, &why, Some(Ok(progress)), now);
            }
            Some(Progress { level, .. }) => format!(
                "Linked to <@{member}>, not banned, and SkyBlock level {level} of at least {min}."
            ),
            None => format!("Linked to <@{member}>, and not banned."),
        };
        self.accept_on_own(player, uuid, reason, now)
    }

    fn accept_on_own(
        &mut self,
        player: &str,
        uuid: PlayerUuid,
        reason: String,
        now: Instant,
    ) -> Vec<Action> {
        let line = self.guild_line(&ACCEPT, player, "");
        let accept = OwnAudited {
            definition: &ACCEPT,
            titles: ("Auto-accept", "Join request accepted"),
            player: player.into(),
            uuid: Some(uuid),
            reason,
        };
        self.run_or_fail(line, accept, now)
    }

    fn not_taken(
        &mut self,
        player: &str,
        uuid: PlayerUuid,
        why: &str,
        progress: Option<Result<Progress, String>>,
        now: Instant,
    ) -> Vec<Action> {
        let note = format!("Auto-accept didn't take this player, because {why}.");
        self.join_request(player, JoinCheck::unbanned(uuid, note), progress, now)
    }
}

// How the bridge found a banned player in the guild.
#[derive(Clone, Copy)]
enum BannedSeen {
    Joined,
    Listed,
}

// The kick of a banned player.
struct BannedKick(OwnAudited);

impl EntryCommand for BannedKick {
    fn definition(&self) -> &'static Definition {
        self.0.definition
    }

    fn player(&self) -> &str {
        &self.0.player
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action> {
        if let Some(uuid) = self.0.uuid {
            core.bans.kicking.remove(&uuid);
        }
        Box::new(self.0).answered(core, outcome, now)
    }
}
