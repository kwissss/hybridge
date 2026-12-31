use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

use super::player_commands::PlayerCommand;
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, PLAYER, Run};
use crate::bridge::answer_style::duration;
use crate::bridge::asking::Asking;
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::calendar::date_and_time;
use crate::bridge::data_ages::OLD_READ;
use crate::bridge::directory::Player;
use crate::bridge::failed_reads::FAILURE_COUNTS;
use crate::bridge::lookup_answers::NO_API_KEY;
use crate::bridge::online_status::{LastLogout, Place, Session};
use crate::bridge::questions::Question;
use crate::bridge::shown_name::ShownName;
use crate::bridge::{Action, Cause, CommandAnswer, Core, PlayerUuid, Requester, unix};

pub const SEEN: Definition = Definition {
    aliases: &["stalk", "whatdoing"],
    category: Some(Category::Guild),
    arguments: &[PLAYER],
    ..Definition::new(
        "seen",
        "Seen",
        "Show if a player is online or when they were",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Chat(seen),
    )
};

// Any member can cause a read, so every answer counts for a while. An online status and
// a guild are old sooner than other data about a player.
const COUNTS: Duration = Duration::from_secs(15 * 60);

#[derive(Default)]
pub(in crate::bridge) struct SeenCommands {
    asking: Asking<(Requester, ShownName)>,
    // The reads that run.
    reading: HashMap<PlayerUuid, Reading>,
    // The last answer about each player, with its time.
    answers: HashMap<PlayerUuid, (Instant, Result<OnlineStatus, String>)>,
}

struct Reading {
    since: SystemTime,
    // The last logout that the bridge saw since then, without a login after it.
    logout: Option<SystemTime>,
    // Of the first member who asked.
    cause: Cause,
}

#[derive(Clone)]
enum OnlineStatus {
    Online(Option<Place>),
    // Hypixel says "offline", as it also does for a player who hides their online status.
    OnlineInGuild,
    Offline(LastLogout),
}

pub(super) fn counts<T>(at: Instant, answer: &Result<T, String>, now: Instant) -> bool {
    let lasts = if answer.is_ok() {
        COUNTS
    } else {
        FAILURE_COUNTS
    };
    now.duration_since(at) < lasts
}

// " in SkyBlock (Hub)", with bold parts.
fn in_place(Place { game, island }: &Place) -> String {
    let island = island.map_or(String::new(), |island| format!(" ({})", bold(island)));
    format!(" in {}{island}", bold(game))
}

fn seen(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let asked = invocation.named_player();
    let requester = invocation.requester;
    let Some(asked) = asked else {
        let prefix = core.settings.command_prefix();
        let text = format!("Name a player, for example {prefix}seen PolarBlunk.");
        return core.lookup_failure(&SEEN, requester, text);
    };
    if !core.settings.lookups() {
        return core.lookup_failure(&SEEN, requester, NO_API_KEY.into());
    }
    let cause = Cause::command(&SEEN, &invocation.caller);
    core.run_player_command(&SEEN, requester, asked, PlayerCommand::Seen, cause, now)
}

impl Core {
    pub(super) fn seen_of(
        &mut self,
        requester: Requester,
        Player { uuid, name }: Player,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        if let Some((at, status)) = self.lookup_commands.seen.answers.get(&uuid)
            && counts(*at, status, now)
            && (status.is_ok() || !self.is_limited(&Question::Session(uuid), now))
        {
            let kept = (*at, status.clone());
            return self.show_online_status(requester, uuid, &name, &kept, now);
        }
        let on_its_way = self.lookup_commands.seen.asking.has(uuid);
        self.lookup_commands
            .seen
            .asking
            .push(uuid, (requester, name));
        if on_its_way {
            return vec![];
        }
        let reading = Reading {
            since: self.wall_time(now),
            logout: None,
            cause: cause.clone(),
        };
        self.lookup_commands.seen.reading.insert(uuid, reading);
        self.ask_hypixel(Question::Session(uuid), cause, now)
    }

    pub(in crate::bridge) fn session_read(
        &mut self,
        uuid: PlayerUuid,
        session: Result<Session, String>,
        now: Instant,
    ) -> Vec<Action> {
        match session {
            Ok(Session::Online(place)) => {
                self.online_status_found(uuid, Ok(OnlineStatus::Online(place)), now)
            }
            // Everyone in the guild sees in the game that the member is online.
            Ok(Session::Offline) if self.sees_online(uuid) => {
                self.online_status_found(uuid, Ok(OnlineStatus::OnlineInGuild), now)
            }
            Ok(Session::Offline) => {
                let Some(reading) = self.lookup_commands.seen.reading.get(&uuid) else {
                    return vec![];
                };
                let cause = reading.cause.clone();
                self.ask_hypixel(Question::LastLogout(uuid), cause, now)
            }
            Err(text) => self.online_status_found(uuid, Err(text), now),
        }
    }

    pub(in crate::bridge) fn last_logout_read(
        &mut self,
        uuid: PlayerUuid,
        logout: Result<LastLogout, String>,
        now: Instant,
    ) -> Vec<Action> {
        self.online_status_found(uuid, logout.map(OnlineStatus::Offline), now)
    }

    // A limit holds the read back, so its text is not kept.
    pub(in crate::bridge) fn seen_limited(
        &mut self,
        uuid: PlayerUuid,
        text: String,
        now: Instant,
    ) -> Vec<Action> {
        self.lookup_commands.seen.reading.remove(&uuid);
        self.online_status_answered(uuid, &(now, Err(text)), now)
    }

    pub(in crate::bridge) fn login_seen(&mut self, uuid: PlayerUuid) {
        if let Some(reading) = self.lookup_commands.seen.reading.get_mut(&uuid) {
            reading.logout = None;
        }
    }

    // A logout that the bridge saw is newer than the kept answer about the player, and than the
    // answer to a read that runs. The kept answer keeps its end, and one that says that the player
    // hides their online status stays. The bridge can learn late whose logout a line shows, so an
    // older one changes nothing.
    pub(in crate::bridge) fn logout_seen(&mut self, uuid: PlayerUuid, logout: SystemTime) {
        if let Some(reading) = self.lookup_commands.seen.reading.get_mut(&uuid)
            && logout >= reading.since
        {
            reading.logout = Some(logout);
        }
        let Some((at, Ok(status))) = self.lookup_commands.seen.answers.get(&uuid) else {
            return;
        };
        if logout < self.wall_time(*at) {
            return;
        }
        match status {
            OnlineStatus::Offline(LastLogout::Hidden | LastLogout::NeverPlayed) => {}
            // Only a new read can tell if the player hides the time of the logout.
            OnlineStatus::OnlineInGuild => {
                self.lookup_commands.seen.answers.remove(&uuid);
            }
            OnlineStatus::Online(_) | OnlineStatus::Offline(_) => {
                let status = OnlineStatus::Offline(LastLogout::At(logout));
                let kept = (*at, Ok(status));
                self.lookup_commands.seen.answers.insert(uuid, kept);
            }
        }
    }

    fn online_status_found(
        &mut self,
        uuid: PlayerUuid,
        status: Result<OnlineStatus, String>,
        now: Instant,
    ) -> Vec<Action> {
        let reading = self.lookup_commands.seen.reading.remove(&uuid);
        let status = match (status, reading.and_then(|reading| reading.logout)) {
            // A later logout from Hypixel is one that the bridge missed.
            (Ok(OnlineStatus::Offline(LastLogout::At(at))), Some(logout)) if at > logout => {
                Ok(OnlineStatus::Offline(LastLogout::At(at)))
            }
            // Hypixel shows this player's status or a time, so they do not hide the logout.
            (
                Ok(
                    OnlineStatus::Online(_)
                    | OnlineStatus::Offline(LastLogout::At(_) | LastLogout::OnlyLogin(_)),
                ),
                Some(logout),
            ) => Ok(OnlineStatus::Offline(LastLogout::At(logout))),
            (status, _) => status,
        };
        let answers = &mut self.lookup_commands.seen.answers;
        answers.retain(|_, (at, status)| counts(*at, status, now));
        let kept = (now, status);
        answers.insert(uuid, kept.clone());
        self.online_status_answered(uuid, &kept, now)
    }

    fn online_status_answered(
        &mut self,
        uuid: PlayerUuid,
        kept: &(Instant, Result<OnlineStatus, String>),
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for (requester, name) in self.lookup_commands.seen.asking.collect(uuid) {
            actions.extend(self.show_online_status(requester, uuid, &name, kept, now));
        }
        actions
    }

    fn show_online_status(
        &mut self,
        requester: Requester,
        uuid: PlayerUuid,
        name: &ShownName,
        (read, status): &(Instant, Result<OnlineStatus, String>),
        now: Instant,
    ) -> Vec<Action> {
        let age = now.duration_since(*read);
        let sees_online = self.sees_online(uuid);
        let status = match status {
            // A login that came after Hypixel's answer.
            Ok(OnlineStatus::Offline(_)) if sees_online => &OnlineStatus::Online(None),
            // The game is as old as the answer.
            Ok(OnlineStatus::Online(_)) if sees_online && age >= OLD_READ => {
                &OnlineStatus::Online(None)
            }
            Ok(OnlineStatus::OnlineInGuild) => &OnlineStatus::Online(None),
            Ok(status) => status,
            Err(text) => return self.lookup_failure(&SEEN, requester, text.clone()),
        };
        let player = bold(name.plain());
        let answer = match status {
            OnlineStatus::Online(place) if age >= OLD_READ && !sees_online => {
                let end = place.as_ref().map_or(".".into(), in_place);
                let minutes = bold(format!("{} minutes", age.as_secs() / 60));
                let line = format!("{player} was online {minutes} ago{end}");
                let at = unix(self.wall_time(*read));
                let post = format!("**{name}** was online <t:{at}:R>{}", on_discord(&end));
                CommandAnswer::in_game(line).posted_as(post)
            }
            OnlineStatus::Online(Some(place)) => {
                let place = in_place(place);
                CommandAnswer::in_game(format!("{player} is currently online{place}"))
            }
            OnlineStatus::Online(None) | OnlineStatus::OnlineInGuild => {
                CommandAnswer::in_game(format!("{player} is {}.", bold("online")))
            }
            OnlineStatus::Offline(logout @ (LastLogout::At(at) | LastLogout::OnlyLogin(at))) => {
                // Pridge has a rule for the logout, without a period.
                let (did, end) = match logout {
                    LastLogout::OnlyLogin(_) => ("last logged in", "."),
                    _ => ("was last logged out", ""),
                };
                let ago = (self.wall_time(now).duration_since(*at)).unwrap_or_default();
                let line = format!(
                    "{player} {did} {} ago on {}{end}",
                    bold(duration(ago)),
                    date_and_time(*at)
                );
                let at = unix(*at);
                let post = format!("**{name}** {did} <t:{at}:R>, <t:{at}:f>{end}");
                CommandAnswer::in_game(line).posted_as(post)
            }
            OnlineStatus::Offline(LastLogout::Hidden) => CommandAnswer::in_game(format!(
                "{} hides their online status on Hypixel.",
                name.plain()
            )),
            OnlineStatus::Offline(LastLogout::NeverPlayed) => {
                CommandAnswer::in_game(format!("{} has never played on Hypixel.", name.plain()))
            }
        };
        self.answer(requester, answer)
    }
}
