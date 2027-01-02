use std::time::{Instant, SystemTime};

use super::audit_entries::OwnAudited;
use super::bans::Ban;
use super::cards::{RED, YELLOW, alert};
use super::commands::Definition;
use super::commands::accept::ACCEPT;
use super::commands::kick::KICK;
use super::directory::{Player, Unknown, Waiting};
use super::disabled::{Feature, WHO_GRANTS_IT};
use super::discord_text::OutsideText;
use super::guild_commands::{EntryCommand, Outcome};
use super::guild_minimums::{Check, NoLevel};
use super::in_game::GameLine;
use super::join_cards::JoinCheck;
use super::join_checks::{JoinChecks, Wanted, waits_until};
use super::ranked_name::RankedName;
use super::{Action, AlertKind, Chat, Core, PlayerUuid, PostTag};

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
    pub(super) checks: JoinChecks,
}

pub(super) enum JoinFinding {
    // A join request at this time, which a banned player makes without an Accept button.
    Request(RankedName, Instant),
    // The card of a request at this time, whose player Mojang could not name.
    Card(PostTag, Instant),
}

impl Core {
    // Bans, offers, links, and departures go by UUID.
    pub(super) fn join_requested(&mut self, player: RankedName, now: Instant) -> Vec<Action> {
        let name = player.name.clone();
        let request = JoinFinding::Request(player, now);
        self.joining.finding.push(&name, request);
        self.find_uuid(&name, now)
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
        let mut actions = self.end_offer_and_request(uuid, now);
        actions.extend(self.joined_on(uuid, joined));
        actions
    }

    fn end_offer_and_request(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let mut actions = self.offer_joined(uuid, now);
        actions.extend(self.join_request_joined(uuid));
        actions
    }

    // The member list shows these players in the guild, also one whose join the bridge missed.
    pub(super) fn joined_in_list(&mut self, uuids: &[PlayerUuid], now: Instant) -> Vec<Action> {
        let held_offer = uuids.iter().any(|uuid| self.holds_offer(*uuid));
        let mut actions = Vec::new();
        for uuid in uuids {
            actions.extend(self.end_offer_and_request(*uuid, now));
        }
        // The last read may have counted the offer against a slot that is free.
        if held_offer {
            self.check_slots(now);
        }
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
        player: RankedName,
        found: Result<Player, Unknown>,
        requested: Instant,
        now: Instant,
    ) -> Vec<Action> {
        let until = waits_until(requested);
        // Without the UUID, the ban, link, offer, level, and Coleweight cannot be checked.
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
                return self.join_request_unnamed(player, check, &text, requested, now);
            }
        };
        // Mojang can name the player after an officer let them in.
        if self.joined_since(uuid, requested) || self.listed_since(uuid, requested) {
            return vec![];
        }
        let decision = self.join_decision(uuid, now);
        self.join_decided(player.spelled(name.plain()), uuid, decision, until, now)
    }

    // Mojang could not name the player, and the text says why. The card waits for the UUID.
    fn join_request_unnamed(
        &mut self,
        player: RankedName,
        check: JoinCheck,
        text: &str,
        requested: Instant,
        now: Instant,
    ) -> Vec<Action> {
        fn unknown<T>(looked_up: bool, text: &str) -> Wanted<Result<T, String>> {
            match looked_up {
                true => Wanted::Found(Err(text.into())),
                false => Wanted::NotLookedUp,
            }
        }
        let level = unknown(self.settings.lookups(), text);
        let coleweight = unknown(self.settings.coleweight(), text);
        let name = player.name.clone();
        let actions = self.post_join_card(player, check, level, coleweight, now);
        if let Some(Action::Post { tag, .. }) = actions.last() {
            let card = JoinFinding::Card(*tag, requested);
            self.joining.finding.push(&name, card);
        }
        actions
    }

    pub(super) fn joined_since(&self, uuid: PlayerUuid, requested: Instant) -> bool {
        let joined = self.member_facts(uuid).joined;
        joined.is_some_and(|joined| joined >= self.wall_time(requested))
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

    // The bridge account can be in another guild than the kept one, or is in none.
    fn kick_waits_for_guild(&self) -> bool {
        self.guild_refusal().is_some() || self.bridge_account.outside_guild()
    }

    fn kick_banned(
        &mut self,
        player: &str,
        ban: &Ban,
        seen: BannedSeen,
        now: Instant,
    ) -> Vec<Action> {
        if self.kick_waits_for_guild() {
            self.bans.kick_missed = true;
            return vec![];
        }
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
        let line = self.cut_kick_line(player, ban.uuid, &ban.reason);
        let kick = OwnAudited {
            definition: &KICK,
            titles: (KICK.title, "Member kicked"),
            player: player.into(),
            uuid: Some(ban.uuid),
            by: None,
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

    // A request and the end of its lookups both ask this, because each answer can change
    // while the lookups run.
    pub(super) fn join_decision(&self, uuid: PlayerUuid, now: Instant) -> Decision {
        if let Some(ban) = self.bans.of(uuid) {
            return Decision::Officers(JoinCheck {
                uuid: Some(uuid),
                ban: Ok(Some(ban.reason.clone())),
                note: String::new(),
            });
        }
        let member = self.link_of_uuid(uuid).map(|link| link.discord);
        if let Some(ban) = member.and_then(|member| self.ban_of(member, now)) {
            let player = self.shown_name(&ban.uuid);
            let note = format!("Their Discord account is also linked to a ban of {player}.");
            return Decision::Officers(JoinCheck::unbanned(uuid, note));
        }
        if self.guild_refusal().is_some() {
            return Decision::Officers(JoinCheck::unbanned(uuid, ""));
        }
        // The waitlist already let the offer holder in, so auto-accept need not be on.
        if self.holds_offer(uuid) {
            return Decision::Accept("Holds an offer from the waitlist.".into());
        }
        let waitlist_first = !self.queued_members().is_empty() || self.offers_hold_slots();
        // Nobody skips the line by accident, so the officers see where the player stands.
        if (self.waitlist_open() && waitlist_first)
            || !self.settings.auto_accept()
            || !self.can_run(Feature::AutoAccept)
        {
            return Decision::Officers(JoinCheck::unbanned(uuid, ""));
        }
        let checks = (self.settings.level_check(), self.settings.place_check());
        let why = match checks {
            _ if self.link_of_uuid(uuid).is_none() => "they have no linked Discord account",
            (Check::CannotRun(NoLevel::NoKey), _) => {
                "there's no Hypixel API key to check the SkyBlock level"
            }
            (Check::CannotRun(NoLevel::GuildKeyAlone), _) => {
                "the Guild key reads only guild members and the API key is missing"
            }
            (_, Check::CannotRun(())) => {
                "there's a minimum Coleweight place, but Coleweight is off"
            }
            _ => return Decision::Minimums,
        };
        Decision::not_taken(uuid, why)
    }

    pub(super) fn join_decided(
        &mut self,
        player: RankedName,
        uuid: PlayerUuid,
        decision: Decision,
        until: Instant,
        now: Instant,
    ) -> Vec<Action> {
        match decision {
            Decision::Minimums => self.auto_accept_checks(player, uuid, until, now),
            Decision::Accept(reason) => self.accept_on_own(&player.name, uuid, reason, now),
            Decision::Officers(check) => self.join_request(player, check, until, now),
        }
    }

    fn accept_on_own(
        &mut self,
        player: &str,
        uuid: PlayerUuid,
        reason: String,
        now: Instant,
    ) -> Vec<Action> {
        let line = self.guild_line(&ACCEPT, player, Some(uuid), "");
        let accept = OwnAudited {
            definition: &ACCEPT,
            titles: ("Auto-accept", "Join request accepted"),
            player: player.into(),
            uuid: Some(uuid),
            by: None,
            reason,
        };
        self.run_or_fail(line, accept, now)
    }
}

// What happens to a join request.
pub(super) enum Decision {
    // Auto-accept takes the player who meets the minimums.
    Minimums,
    // With the reason for the audit entry.
    Accept(String),
    Officers(JoinCheck),
}

impl Decision {
    pub(super) fn not_taken(uuid: PlayerUuid, why: &str) -> Self {
        let note = format!("Auto-accept didn't take this player, because {why}.");
        Self::Officers(JoinCheck::unbanned(uuid, note))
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

    fn uuid(&self) -> Option<PlayerUuid> {
        self.0.uuid
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action> {
        if let Some(uuid) = self.0.uuid {
            core.bans.kicking.remove(&uuid);
        }
        core.bans.kick_missed |= core.kick_waits_for_guild();
        Box::new(self.0).answered(core, outcome, now)
    }
}
