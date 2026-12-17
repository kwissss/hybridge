use std::collections::VecDeque;
use std::time::{Instant, SystemTime};

use super::awaiting::{NO_ANSWER, Waiter};
use super::chat_line::Notification;
use super::commands::Definition;
use super::commands::guild::{self, ACCEPT, INVITE};
use super::commands::level::SkyBlockLevel;
use super::commands::{replies, result_embed};
use super::embeds::{Embed, GREEN, RED, YELLOW, alert};
use super::join_cards::JoinCheck;
use super::lookups::MemberProfile;
use super::lookups::UuidUse;
use super::{Action, Chat, Core, in_game};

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

// A guild command that the bridge runs without an officer, while it waits for Hypixel's reply.
enum Step {
    // A join request, with why the bridge accepts it, for the audit entry.
    Accept { player: String, reason: String },
    // The invite of a waitlist offer.
    Invite { player: String },
}

impl Step {
    fn player(&self) -> &str {
        match self {
            Step::Accept { player, .. } | Step::Invite { player } => player,
        }
    }

    fn definition(&self) -> &'static Definition {
        match self {
            Step::Accept { .. } => &ACCEPT,
            Step::Invite { .. } => &INVITE,
        }
    }
}

#[derive(Default)]
pub struct Joining {
    steps: VecDeque<Step>,
}

fn accept_audit(player: String, reason: String, reply: &str, color: u32) -> Action {
    Action::audit(Embed {
        fields: vec![
            ("Player".into(), player),
            ("Reason".into(), reason),
            ("Reply".into(), reply.into()),
        ],
        ..result_embed("Auto-accept", "", color)
    })
}

impl Core {
    // Without bans, offers, and departures, the check needs no UUID.
    pub(super) fn join_requested(&mut self, player: &str, now: Instant) -> Vec<Action> {
        if self.bans.all().is_empty()
            && self.waitlist.offers.is_empty()
            && self.departures.is_empty()
        {
            return self.join_unbanned(player, None, now);
        }
        self.find_uuid(player, UuidUse::JoinRequest, now)
    }

    // Hypixel lets a player in without the bridge, such as through an officer's invite.
    pub(super) fn guild_joined(
        &mut self,
        kind: Notification,
        player: &str,
        now: Instant,
    ) -> Vec<Action> {
        if kind != Notification::JoinedGuild {
            return vec![];
        }
        let at = self.wall_time(now);
        let mut actions = self.join_request_joined(player);
        if self.bans.all().is_empty() && self.waitlist.offers.is_empty() {
            self.welcome(player);
            actions.extend(self.find_uuid(player, UuidUse::JoinDate(at), now));
            return actions;
        }
        actions.extend(self.find_uuid(player, UuidUse::Joined(at), now));
        actions
    }

    fn welcome(&mut self, player: &str) {
        if self.settings.welcome && !self.bridge_account.is(player) {
            let text = self.settings.welcome_template.replace(PLAYER, player);
            self.answer_in_game(Some(Chat::Guild), text);
        }
    }

    // A failed check leaves the decision to the officers, with the reason.
    pub(super) fn join_request_checked(
        &mut self,
        player: &str,
        uuid: Result<String, String>,
        now: Instant,
    ) -> Vec<Action> {
        let uuid = match uuid {
            Ok(uuid) => uuid,
            // The history can wait, and the offer holder is found by name.
            Err(_) if self.bans.all().is_empty() => return self.join_unbanned(player, None, now),
            Err(text) => {
                let check = JoinCheck {
                    ban: Err(text),
                    note: String::new(),
                };
                return self.join_request(player, check, None, now);
            }
        };
        if let Some(ban) = self.bans.of(&uuid) {
            let check = JoinCheck {
                ban: Ok(Some(ban.reason.clone())),
                note: String::new(),
            };
            return self.join_request(player, check, None, now);
        }
        self.join_unbanned(player, Some(&uuid), now)
    }

    pub(super) fn join_checked(
        &mut self,
        player: &str,
        uuid: Result<String, String>,
        joined: SystemTime,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = self.offer_joined(player, uuid.as_deref().ok(), now);
        if let Ok(uuid) = &uuid {
            actions.extend(self.joined_on(uuid, joined));
        }
        let ban = match uuid {
            Ok(uuid) => self.bans.of(&uuid).cloned(),
            // Only the offer needed the UUID.
            Err(_) if self.bans.all().is_empty() => None,
            Err(text) => {
                let text = format!("Hybridge could not check whether {player} is banned. {text}");
                actions.push(Action::alert(alert(text, YELLOW)));
                None
            }
        };
        let Some(ban) = ban else {
            self.welcome(player);
            return actions;
        };
        let line = self.kick_line(player, &ban.reason);
        self.send_queue.push(line);
        let text = format!(
            "{player} joined the guild but is banned, so Hybridge kicks them. Reason: {}",
            ban.reason
        );
        actions.push(Action::alert(alert(text, RED)));
        actions
    }

    // The ban check came first, so the player is not banned.
    pub(super) fn join_unbanned(
        &mut self,
        player: &str,
        uuid: Option<&str>,
        now: Instant,
    ) -> Vec<Action> {
        // The waitlist already let the offer holder in, so auto-accept need not be on.
        if self.offer_of(player, uuid).is_some() {
            self.run_step(Step::Accept {
                player: player.into(),
                reason: "Holds an offer from the waitlist.".into(),
            });
            return vec![];
        }
        let queue = self.waitlist.queue.len();
        // Each open offer holds a slot, also when nobody else waits.
        let offers = !self.waitlist.offers.is_empty();
        // Nobody skips the line by accident, so the officers see where the player stands.
        if (self.waitlist_open() && (queue > 0 || offers)) || !self.settings.auto_accept {
            return self.join_request(player, JoinCheck::unbanned(""), None, now);
        }
        if self.settings.min_level == 0 || self.links.of_player(player).is_none() {
            return self.auto_accept(player, None, now);
        }
        if !self.settings.lookups {
            return self.not_taken(
                player,
                "lookups are not configured, so Hybridge cannot check the SkyBlock level",
                None,
                now,
            );
        }
        let outcomes = self.lookups.level_for_auto_accept(player.into(), now);
        self.lookup_outcomes(outcomes, now)
    }

    pub(super) fn join_level_found(
        &mut self,
        player: &str,
        profile: Result<MemberProfile, String>,
        now: Instant,
    ) -> Vec<Action> {
        match profile {
            Ok(profile) => self.auto_accept(player, Some(SkyBlockLevel::of(&profile).level()), now),
            Err(text) => {
                let why = "Hybridge could not check the SkyBlock level";
                self.not_taken(player, why, Some(Err(text)), now)
            }
        }
    }

    // The level is None when no minimum applies.
    fn auto_accept(&mut self, player: &str, level: Option<u64>, now: Instant) -> Vec<Action> {
        let Some(member) = self.links.of_player(player).map(|link| link.discord) else {
            let why = "they have no linked Discord account";
            return self.not_taken(player, why, level.map(Ok), now);
        };
        let min = self.settings.min_level;
        let reason = match level {
            Some(level) if level < u64::from(min) => {
                let why = format!("their SkyBlock level is {level}, below the minimum of {min}");
                return self.not_taken(player, &why, Some(Ok(level)), now);
            }
            Some(level) => format!(
                "Linked to <@{member}>, not banned, and SkyBlock level {level} of at least {min}."
            ),
            None => format!("Linked to <@{member}>, and not banned."),
        };
        self.run_step(Step::Accept {
            player: player.into(),
            reason,
        });
        vec![]
    }

    pub(super) fn invite_on_own(&mut self, player: &str) {
        self.run_step(Step::Invite {
            player: player.into(),
        });
    }

    fn run_step(&mut self, step: Step) {
        let line = self.guild_line(step.definition(), step.player(), "");
        self.send_queue.push(line.clone());
        self.awaiting.push(Waiter::Joining, &line);
        self.joining.steps.push_back(step);
    }

    fn not_taken(
        &mut self,
        player: &str,
        why: &str,
        level: Option<Result<u64, String>>,
        now: Instant,
    ) -> Vec<Action> {
        let note = format!("Auto-accept did not take this player, because {why}.");
        self.join_request(player, JoinCheck::unbanned(note), level, now)
    }

    // Hypixel answers guild commands in order, so a reply belongs to the oldest step.
    pub(super) fn joining_reply(&mut self, line: &str) -> Option<Vec<Action>> {
        if !self.awaiting.order().contains(&Waiter::Joining) {
            return None;
        }
        let step = self.joining.steps.front()?;
        let guild = guild::of(step.definition());
        let account = self.bridge_account.name();
        let (reply, success) = replies::answer(guild.succeeded, step.player(), line, account)?;
        self.awaiting.done(Waiter::Joining);
        let step = self.joining.steps.pop_front()?;
        let reply = (guild.explain)(step.player(), reply);
        Some(match step {
            Step::Accept { player, reason } => {
                let color = if success { GREEN } else { RED };
                vec![accept_audit(player, reason, &reply, color)]
            }
            Step::Invite { .. } if success => vec![],
            Step::Invite { player } => {
                self.invite_failed(&player, &format!("Hypixel said: {reply}"), RED)
            }
        })
    }

    pub(super) fn joining_expired(&mut self) -> Vec<Action> {
        match self.joining.steps.pop_front() {
            Some(Step::Accept { player, reason }) => {
                vec![accept_audit(player, reason, NO_ANSWER, YELLOW)]
            }
            Some(Step::Invite { player }) => self.invite_failed(&player, NO_ANSWER, YELLOW),
            None => vec![],
        }
    }
}
