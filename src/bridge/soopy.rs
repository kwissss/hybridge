use std::time::{Duration, Instant};

use serde_json::Value;

use super::commands::CORRECTION_COOLDOWN;
use super::commands::run::{cooldown_owner, without_padding, without_signs};
use super::directory::{Missing, Player, Unknown, Waiting};
use super::fetch_queue::{Fetch, Fetched, unavailable};
use super::{Action, Caller, CommandAnswer, CooldownOwner, Core, Requester};

// An item, a mob, or a guild can have a name of several words.
const ANY: usize = usize::MAX;

type Command = (&'static str, Option<usize>, usize, &'static [&'static str]);

// The SkyBlock commands of https://soopy.dev/commands/list, each with the place of the player in its
// arguments, with their number, and with its aliases. The number leaves out `current`, which picks
// the current profile, and a type that only changes Soopy's raw output. Its other commands
// stay out: the bridge account would repeat any text from the web in guild chat, and Hypixel could
// mute it. The list gives `catacomb` to `sblvl` too.
const COMMANDS: [Command; 50] = [
    ("nw", Some(0), 1, &["networth"]),
    ("skills", Some(0), 1, &[]),
    ("skilllevel", Some(1), 2, &["sl"]),
    ("skillaverage", Some(0), 1, &["sa"]),
    ("overflowskills", Some(0), 1, &["oskills"]),
    ("overflowskillaverage", Some(0), 1, &["osa"]),
    ("skill", None, 3, &[]),
    ("calcskill", None, 2, &[]),
    ("sblvl", Some(0), 1, &["skyblocklevel", "sblevel"]),
    ("dungeon", Some(0), 1, &["catacombs", "catacomb", "cata"]),
    ("currdungeon", Some(0), 1, &["dungeonteam", "dungeonsteam"]),
    ("classaverage", Some(0), 1, &["ca"]),
    ("secrets", Some(0), 1, &[]),
    ("floorstats", Some(0), 2, &[]),
    ("runstillcata", Some(0), 3, &[]),
    ("runstillclassaverage", Some(0), 3, &["rtca"]),
    ("runstillclassaverageoverflow", Some(0), 3, &["rtcao"]),
    ("runstillclasslvl", Some(0), 5, &[]),
    ("kuudra", Some(0), 1, &[]),
    ("slayer", Some(0), 1, &[]),
    ("dojo", Some(0), 1, &[]),
    ("faction", Some(0), 1, &[]),
    ("bestiary", Some(0), 1, &[]),
    ("trophyfishes", Some(0), ANY, &["trophyfish"]),
    ("hotm", Some(0), 1, &[]),
    ("powder", Some(0), 1, &[]),
    ("gemstones", Some(0), 1, &[]),
    ("nucleus", Some(0), 1, &[]),
    ("chevent", None, 1, &["chevents"]),
    ("collection", Some(0), ANY, &["coll"]),
    ("sack", Some(0), ANY, &[]),
    ("essence", Some(0), 1, &[]),
    ("kills", Some(0), ANY, &[]),
    ("deaths", Some(0), ANY, &[]),
    ("pet", Some(0), 1, &[]),
    ("weight", Some(0), 1, &[]),
    ("bank", Some(0), 1, &["purse", "coins"]),
    ("ehp", None, 2, &[]),
    ("auctions", Some(0), 1, &["ah"]),
    ("bazzar", None, ANY, &["bz"]),
    ("lowestbin", None, ANY, &["bin"]),
    ("mayor", None, 0, &[]),
    ("nextmayor", None, 0, &[]),
    ("guild", None, ANY, &[]),
    ("guildof", Some(0), 1, &[]),
    ("lbpos", Some(0), 3, &[]),
    ("stathistory", Some(0), 2, &[]),
    ("irlworth", None, 1, &[]),
    ("whatdoing", Some(0), 1, &["stalk"]),
    ("timesinceapiupdated", Some(0), 1, &[]),
];

// Mojang can hold a lookup for a minute, and the player waits.
const NAME_WAIT: Duration = Duration::from_secs(3);

// A longer line is chat that happens to start with a command, and chat must not go to soopy.dev.
const LONGEST_COMMAND: usize = 100;

#[derive(Default)]
pub(super) struct Soopy {
    asked: Vec<(Fetch, Requester, CooldownOwner)>,
    // The requests whose player the player directory looks up first, with when they were asked.
    pub finding: Waiting<(Fetch, Instant)>,
}

impl Core {
    // The Soopy command that the message is, as Soopy reads it: the name and the arguments.
    pub(super) fn soopy_command(&self, text: &str) -> Option<String> {
        if !self.settings.soopy_commands() {
            return None;
        }
        let line = text.lines().next()?;
        let typed = line.strip_prefix(self.settings.soopy_prefix())?;
        let line = without_signs(without_padding(typed));
        if line.chars().count() > LONGEST_COMMAND {
            return None;
        }
        let mut words = line.split(char::is_whitespace);
        let typed = without_signs(words.next()?);
        let (name, place, most, _) = find(typed)?;
        // Players put any characters after a command that they send again, and some stop Soopy's
        // answer.
        let mut taken = 0;
        let arguments = words.filter_map(|word| {
            // Only the name of an item, a mob, or a guild can end in a sign.
            let bare = without_signs(word);
            if bare.is_empty() || bare.eq_ignore_ascii_case("current") {
                return Some(bare).filter(|word| !word.is_empty());
            }
            let free_text = *most == ANY && *place != Some(taken);
            taken += 1;
            (taken <= *most).then_some(if free_text { word } else { bare })
        });
        let words = std::iter::once(*name).chain(arguments);
        Some(words.collect::<Vec<_>>().join(" "))
    }

    // A refused command gets no reply, so it cannot flood guild chat.
    pub(super) fn ask_soopy(
        &mut self,
        command: String,
        caller: &Caller,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        if self.cooling_down(caller, "soopy", now) {
            return vec![];
        }
        self.start_cooldown(caller, "soopy", CORRECTION_COOLDOWN, now);
        let own = match caller {
            Caller::Game(player) => Some(player.name.plain().to_string()),
            Caller::Discord(member) => (self.links.of_discord(*member))
                .map(|link| self.link_name(link).plain().to_string()),
        };
        let player = player_place(&command).map(|place| arguments(&command).nth(place));
        if own.is_none() && player == Some(None) {
            let hint = format!(
                "Name a player, for example {}nw PolarBlunk, or link your Minecraft account with /link.",
                self.settings.soopy_prefix()
            );
            return self.answer(requester, CommandAnswer::in_game(hint));
        }
        let named = player.flatten().map(String::from);
        // Soopy needs the player who asks only when the command names none.
        let user = own.unwrap_or_default();
        let fetch = Fetch::Soopy { user, command };
        // A corrected command replaces the one that still waits.
        let owner = cooldown_owner(caller);
        self.soopy.asked.retain(|(waiting, _, asker)| {
            *asker != owner || command_name(waiting) != command_name(&fetch)
        });
        self.soopy.asked.push((fetch.clone(), requester, owner));
        match named {
            Some(name) => {
                self.soopy.finding.push(&name, (fetch, now));
                self.find_uuid(&name, now)
            }
            None => self.send_to_soopy(fetch, now),
        }
    }

    // While Mojang does not answer, Soopy gets the name unchecked.
    pub(super) fn soopy_tick(&mut self, now: Instant) -> Vec<Action> {
        let late = (self.soopy.finding).extract(|(_, asked)| now >= *asked + NAME_WAIT);
        (late.into_iter())
            .flat_map(|(fetch, _)| self.send_to_soopy(fetch, now))
            .collect()
    }

    // Soopy never answers for a name that does not exist.
    pub(super) fn soopy_player_found(
        &mut self,
        fetch: Fetch,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        match found {
            Err(unknown) if unknown.missing != Missing::Unavailable => {
                self.answer_soopy(&fetch, unknown.text().plain())
            }
            _ => self.send_to_soopy(fetch, now),
        }
    }

    fn send_to_soopy(&mut self, fetch: Fetch, now: Instant) -> Vec<Action> {
        // A corrected command replaced it.
        if !self.soopy.asked.iter().any(|(asked, ..)| *asked == fetch) {
            return vec![];
        }
        // A failure here would also reach everyone who waits for the answer on its way.
        if self.fetches.soopy_throttled(now) && !self.fetches.already_asked(&fetch) {
            return self.answer_soopy(&fetch, &unavailable(&fetch));
        }
        self.fetch(fetch, now)
    }

    pub(super) fn soopy_fetched(&mut self, fetched: Fetched) -> Vec<Action> {
        let line = match soopy_text(&fetched) {
            Some(text) => format!("Soopy: {text}"),
            None => unavailable(&fetched.fetch),
        };
        self.answer_soopy(&fetched.fetch, &line)
    }

    fn answer_soopy(&mut self, fetch: &Fetch, line: &str) -> Vec<Action> {
        let asked: Vec<_> = (self.soopy.asked)
            .extract_if(.., |(asked, ..)| asked == fetch)
            .collect();
        asked
            .into_iter()
            .flat_map(|(_, requester, _)| {
                let answer = CommandAnswer::in_game(line.into()).outside();
                self.answer(requester, answer)
            })
            .collect()
    }
}

fn find(typed: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|(name, .., aliases)| {
        std::iter::once(name)
            .chain(*aliases)
            .any(|known| known.eq_ignore_ascii_case(typed))
    })
}

pub(super) fn is_command(name: &str) -> bool {
    find(name).is_some()
}

fn command_name(fetch: &Fetch) -> Option<&str> {
    match fetch {
        Fetch::Soopy { command, .. } => command.split(' ').next(),
        _ => None,
    }
}

fn arguments(command: &str) -> impl Iterator<Item = &str> {
    (command.split(' ').skip(1)).filter(|word| !word.eq_ignore_ascii_case("current"))
}

// The place of the player in the arguments, for a command that is about a player.
fn player_place(command: &str) -> Option<usize> {
    let name = command.split(' ').next()?;
    let (_, place, ..) = COMMANDS.iter().find(|(known, ..)| *known == name)?;
    *place
}

// Soopy's answer, or why it refused the command, on one line.
fn soopy_text(fetched: &Fetched) -> Option<String> {
    let response = fetched.result.as_ref().ok()?;
    if response.status != 200 {
        return None;
    }
    let json: Value = serde_json::from_str(&response.body).ok()?;
    let text = json["raw"].as_str().or_else(|| json["cause"].as_str())?;
    let words: Vec<&str> = text.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

// The section of the help card, without its heading. The names stand without the prefix, so that
// the card stays below Discord's limit. In a room of too few characters, the last commands lose
// their short names.
pub(super) fn help_section(prefix: &str, room: usize) -> String {
    let section = |shown: usize, with_short_names: usize| {
        let names: Vec<String> = (COMMANDS[..shown].iter().enumerate())
            .map(|(at, (name, .., aliases))| match aliases {
                [_, ..] if at < with_short_names => format!("{name} ({})", aliases.join(", ")),
                _ => (*name).into(),
            })
            .collect();
        let more = match COMMANDS.len() - shown {
            0 => String::new(),
            more => format!(", and {more} more, which `/help soopy` lists."),
        };
        format!(
            "Type `{prefix}` before one, such as `{prefix}nw`.\n{}{more}",
            names.join(", ")
        )
    };
    let all = COMMANDS.len();
    ((0..=all)
        .rev()
        .map(|with_short_names| section(all, with_short_names)))
    .chain((2..all).rev().map(|shown| section(shown, 0)))
    .find(|text| text.chars().count() <= room)
    .unwrap_or_else(|| section(1, 0))
}
