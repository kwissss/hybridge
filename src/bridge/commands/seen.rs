use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::player_commands::PlayerCommand;
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, PLAYER, Run};
use crate::bridge::answer_style::duration;
use crate::bridge::bold::bold;
use crate::bridge::calendar::date_and_time;
use crate::bridge::directory::Player;
use crate::bridge::lookup_answers::{AskedPlayer, NO_API_KEY};
use crate::bridge::lookups::{Asking, Question};
use crate::bridge::online_status::{LastLogout, Place, Session};
use crate::bridge::shown_name::ShownName;
use crate::bridge::{Action, CommandAnswer, Core, PlayerUuid, Requester, unix};

pub const SEEN: Definition = Definition {
    name: "seen",
    aliases: &[],
    title: "Seen",
    description: "Show if a player is online or when they were",
    category: Some(Category::Guild),
    game_help: None,
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[PLAYER],
    run: Run::Chat(seen),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub(super) const COMMANDS: &[Definition] = &[SEEN];

// Any member can cause a read, so every answer, also a failed one, counts for this long.
const COUNTS: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(in crate::bridge) struct SeenCommands {
    asking: Asking<(Requester, ShownName)>,
    // The last answer about each player, with its time.
    answers: HashMap<PlayerUuid, (Instant, Result<OnlineStatus, String>)>,
}

#[derive(Clone)]
enum OnlineStatus {
    Online(Option<Place>),
    Offline(LastLogout),
}

fn seen(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let argument = invocation.argument();
    let requester = invocation.requester;
    let Some(player) = argument else {
        let prefix = core.settings.command_prefix();
        let text = format!("Name a player, for example {prefix}seen PolarBlunk.");
        return core.lookup_failure(&SEEN, requester, text);
    };
    if !core.settings.lookups() {
        return core.lookup_failure(&SEEN, requester, NO_API_KEY.into());
    }
    let asked = AskedPlayer::Named(player);
    core.run_player_command(&SEEN, requester, asked, PlayerCommand::Seen, now)
}

impl Core {
    pub(super) fn seen_of(
        &mut self,
        requester: Requester,
        Player { uuid, name }: Player,
        now: Instant,
    ) -> Vec<Action> {
        if let Some((at, status)) = self.seen_commands.answers.get(&uuid)
            && now.duration_since(*at) < COUNTS
        {
            let status = status.clone();
            return self.show_online_status(requester, uuid, &name, &status, now);
        }
        let on_its_way = self.seen_commands.asking.has(uuid);
        self.seen_commands.asking.push(uuid, (requester, name));
        if on_its_way {
            return vec![];
        }
        self.ask_hypixel(Question::Session(uuid), now)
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
                self.online_status_found(uuid, Ok(OnlineStatus::Online(None)), now)
            }
            Ok(Session::Offline) => self.ask_hypixel(Question::LastLogout(uuid), now),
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

    fn online_status_found(
        &mut self,
        uuid: PlayerUuid,
        status: Result<OnlineStatus, String>,
        now: Instant,
    ) -> Vec<Action> {
        let answers = &mut self.seen_commands.answers;
        answers.retain(|_, (at, _)| now.duration_since(*at) < COUNTS);
        answers.insert(uuid, (now, status.clone()));
        let mut actions = Vec::new();
        for (requester, name) in self.seen_commands.asking.collect(uuid) {
            actions.extend(self.show_online_status(requester, uuid, &name, &status, now));
        }
        actions
    }

    fn show_online_status(
        &mut self,
        requester: Requester,
        uuid: PlayerUuid,
        name: &ShownName,
        status: &Result<OnlineStatus, String>,
        now: Instant,
    ) -> Vec<Action> {
        let status = match status {
            // A login that came after Hypixel's answer.
            Ok(OnlineStatus::Offline(_)) if self.sees_online(uuid) => &OnlineStatus::Online(None),
            Ok(status) => status,
            Err(text) => return self.lookup_failure(&SEEN, requester, text.clone()),
        };
        let player = bold(name.plain());
        let answer = match status {
            OnlineStatus::Online(Some(Place { game, island })) => {
                let island = island.map_or(String::new(), |island| format!(" ({})", bold(island)));
                let game = bold(game);
                CommandAnswer::in_game(format!("{player} is currently online in {game}{island}"))
            }
            OnlineStatus::Online(None) => {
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
