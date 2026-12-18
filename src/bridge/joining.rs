use std::num::NonZeroU64;
use std::time::{Instant, SystemTime};

use super::cards::{RED, YELLOW, alert};
use super::commands::guild::{ACCEPT, INVITE, KICK};
use super::commands::level::skyblock_level;
use super::directory::{Player, Unknown, Waiting};
use super::game_permissions::GamePermission;
use super::join_cards::JoinCheck;
use super::lookups::{MemberProfile, Purpose};
use super::runner::{Outcome, Owner};
use super::{Action, Card, Chat, Core, PlayerUuid, in_game};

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
    let (longest, _) = in_game::censor(&text.replace(PLAYER, LONGEST_NAME), filtered_words);
    let length = in_game::hypixel_safe(&longest).len();
    let room = in_game::line_room(Chat::Guild);
    if length > room {
        return Err(format!(
            "The welcome message is too long for one line of guild chat. With a 16-character name and after the filtered words, it can have at most {room} characters, and this one has {length}. Some letters and symbols, such as é, count as more than one."
        ));
    }
    Ok(text.into())
}

#[derive(Default)]
pub struct Joining {
    pub(super) finding: Waiting<JoinFinding>,
}

pub(super) enum JoinFinding {
    // A join request, which a banned player makes without an Accept button.
    Request,
}

pub(super) fn own_audit(
    title: &'static str,
    player: String,
    reason: String,
    outcome: Outcome,
) -> Action {
    let (reply, color) = outcome.reply();
    Action::audit(Card::titled(title, "", color).with_facts(vec![
        ("Player".into(), player),
        ("Reason".into(), reason),
        ("Reply".into(), reply),
    ]))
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
        let at_once = self.bans.all().is_empty() && self.waitlist.offers.is_empty();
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
                let text = unknown.text();
                let ban = match self.bans.all().is_empty() {
                    true => Ok(None),
                    false => Err(text.clone()),
                };
                let check = JoinCheck {
                    uuid: None,
                    ban,
                    note: String::new(),
                };
                let level = self.settings.lookups().then_some(Err(text));
                return self.join_request(&unknown.name, check, level, now);
            }
        };
        if let Some(ban) = self.bans.of(uuid) {
            let check = JoinCheck {
                uuid: Some(uuid),
                ban: Ok(Some(ban.reason.clone())),
                note: String::new(),
            };
            return self.join_request(&name, check, None, now);
        }
        self.join_unbanned(&name, uuid, now)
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
            Ok(Player { uuid, name }) => (name, self.bans.of(uuid).cloned()),
            // Only the offer needed the UUID.
            Err(unknown) if self.bans.all().is_empty() => (unknown.name, None),
            Err(unknown) => {
                let player = &unknown.name;
                let text = unknown.text();
                let text = format!("Hybridge could not check whether {player} is banned. {text}");
                actions.push(Action::alert(alert(text, YELLOW)));
                (unknown.name, None)
            }
        };
        let player = player.as_str();
        let Some(ban) = ban else {
            self.welcome(player);
            return actions;
        };
        if !self.may_in_game(GamePermission::Kick) {
            let text = format!(
                "{player} joined the guild but is banned. Hybridge can't kick them until the bridge account has Kick Members in /g permissions."
            );
            actions.push(Action::alert(alert(text, RED)));
            return actions;
        }
        let owner = Owner::Audit {
            title: KICK.title,
            player: player.into(),
            reason: format!("Banned: {}", ban.reason),
            needs: GamePermission::Kick,
        };
        self.run_on_own(&KICK, player, &ban.reason, owner);
        let text = format!(
            "{player} joined the guild but is banned, so Hybridge kicks them. Reason: {}",
            ban.reason
        );
        actions.push(Action::alert(alert(text, RED)));
        actions
    }

    // The ban check came first, so the player is not banned.
    fn join_unbanned(&mut self, player: &str, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        // The waitlist already let the offer holder in, so auto-accept need not be on.
        if self.offer_of(uuid).is_some() {
            self.accept_on_own(player, "Holds an offer from the waitlist.".into());
            return vec![];
        }
        let queue = self.waitlist.queue.len();
        // Each open offer holds a slot, also when nobody else waits.
        let offers = !self.waitlist.offers.is_empty();
        // Nobody skips the line by accident, so the officers see where the player stands.
        if (self.waitlist_open() && (queue > 0 || offers))
            || !self.settings.auto_accept()
            || !self.may_in_game(GamePermission::Invite)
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
                "lookups are not configured, so Hybridge cannot check the SkyBlock level",
                None,
                now,
            );
        }
        self.look_up_uuid(player, uuid, Purpose::AutoAccept(uuid), now)
    }

    pub(super) fn join_level_found(
        &mut self,
        player: &str,
        uuid: PlayerUuid,
        profile: Result<MemberProfile, String>,
        now: Instant,
    ) -> Vec<Action> {
        match profile {
            Ok(profile) => self.auto_accept(player, uuid, Some(skyblock_level(&profile)), now),
            Err(text) => {
                let why = "Hybridge could not check the SkyBlock level";
                self.not_taken(player, uuid, why, Some(Err(text)), now)
            }
        }
    }

    // The level is None when no minimum applies.
    fn auto_accept(
        &mut self,
        player: &str,
        uuid: PlayerUuid,
        level: Option<u64>,
        now: Instant,
    ) -> Vec<Action> {
        let Some(member) = self.link_of_uuid(uuid).map(|link| link.discord) else {
            let why = "they have no linked Discord account";
            return self.not_taken(player, uuid, why, level.map(Ok), now);
        };
        let min = self.settings.min_level();
        let reason = match level {
            Some(level) if level < u64::from(min) => {
                let why = format!("their SkyBlock level is {level}, below the minimum of {min}");
                return self.not_taken(player, uuid, &why, Some(Ok(level)), now);
            }
            Some(level) => format!(
                "Linked to <@{member}>, not banned, and SkyBlock level {level} of at least {min}."
            ),
            None => format!("Linked to <@{member}>, and not banned."),
        };
        self.accept_on_own(player, reason);
        vec![]
    }

    pub(super) fn invite_on_own(&mut self, player: &str, member: NonZeroU64) {
        let owner = Owner::Offer {
            player: player.into(),
            member,
        };
        self.run_on_own(&INVITE, player, "", owner);
    }

    fn accept_on_own(&mut self, player: &str, reason: String) {
        let owner = Owner::Audit {
            title: "Auto-accept",
            player: player.into(),
            reason,
            needs: GamePermission::Invite,
        };
        self.run_on_own(&ACCEPT, player, "", owner);
    }

    fn not_taken(
        &mut self,
        player: &str,
        uuid: PlayerUuid,
        why: &str,
        level: Option<Result<u64, String>>,
        now: Instant,
    ) -> Vec<Action> {
        let note = format!("Auto-accept did not take this player, because {why}.");
        self.join_request(player, JoinCheck::unbanned(uuid, note), level, now)
    }
}
