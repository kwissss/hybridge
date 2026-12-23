use std::time::Instant;

use serde_json::Value;

use super::commands::CORRECTION_COOLDOWN;
use super::commands::run::{cooldown_owner, without_padding, without_signs};
use super::fetch_queue::{Fetch, Fetched, unavailable};
use super::{Action, Caller, CommandAnswer, CooldownOwner, Core, Requester};

// An item, a mob, or a guild can have a name of several words.
const ANY: usize = usize::MAX;

// The SkyBlock commands of https://soopy.dev/commands/list, each with the place of the player in its
// arguments, with their number, and with its aliases. The number leaves out `current`, which picks
// the current profile, and a type that only changes Soopy's raw output. Its other commands
// stay out: the bridge account would repeat any text from the web in guild chat, and Hypixel could
// mute it. The list gives `catacomb` to `sblvl` too.
const COMMANDS: [(&str, Option<usize>, usize, &[&str]); 50] = [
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

// A longer line is chat that happens to start with a command, and chat must not go to soopy.dev.
const LONGEST_COMMAND: usize = 100;

#[derive(Default)]
pub(super) struct Soopy {
    asked: Vec<(Fetch, Requester, CooldownOwner)>,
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
        let typed = words.next()?;
        let (name, _, most, _) = COMMANDS.iter().find(|(name, .., aliases)| {
            std::iter::once(name)
                .chain(*aliases)
                .any(|known| known.eq_ignore_ascii_case(typed))
        })?;
        // Players put any characters after a command that they send again, and some stop Soopy's
        // answer.
        let mut left = *most;
        let arguments = words.filter(|word| {
            if word.is_empty() || word.eq_ignore_ascii_case("current") {
                return !word.is_empty();
            }
            let fits = left > 0;
            left = left.saturating_sub(1);
            fits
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
        let user = match caller {
            Caller::Game(player) => player.name.plain().to_string(),
            Caller::Discord(member) => match self.links.of_discord(*member) {
                Some(link) => self.link_name(link).plain().to_string(),
                None if needs_own_name(&command) => {
                    let hint = format!(
                        "Name a player, for example {}nw PolarBlunk, or link your Minecraft account with /link.",
                        self.settings.soopy_prefix()
                    );
                    return self.answer(requester, CommandAnswer::in_game(hint), now);
                }
                None => String::new(),
            },
        };
        let fetch = Fetch::Soopy { user, command };
        if self.fetches.soopy_throttled(now) {
            let answer = CommandAnswer::in_game(unavailable(&fetch));
            return self.answer(requester, answer, now);
        }
        // Soopy never answers for a name that does not exist, so a corrected command replaces the
        // one that still waits.
        let owner = cooldown_owner(caller);
        self.soopy.asked.retain(|(waiting, _, asker)| {
            *asker != owner || command_name(waiting) != command_name(&fetch)
        });
        self.soopy.asked.push((fetch.clone(), requester, owner));
        self.fetch(fetch, now)
    }

    pub(super) fn soopy_fetched(&mut self, fetched: Fetched, now: Instant) -> Vec<Action> {
        let line = match soopy_text(&fetched) {
            Some(text) => format!("Soopy: {text}"),
            None => unavailable(&fetched.fetch),
        };
        let asked: Vec<_> = (self.soopy.asked)
            .extract_if(.., |(fetch, ..)| *fetch == fetched.fetch)
            .collect();
        asked
            .into_iter()
            .flat_map(|(_, requester, _)| {
                let answer = CommandAnswer::in_game(line.clone()).outside();
                self.answer(requester, answer, now)
            })
            .collect()
    }
}

fn command_name(fetch: &Fetch) -> Option<&str> {
    match fetch {
        Fetch::Soopy { command, .. } => command.split(' ').next(),
        _ => None,
    }
}

// Whether Soopy answers the command about the player who asks, because it names no other.
fn needs_own_name(command: &str) -> bool {
    let mut words = command.split(' ');
    let name = words.next().unwrap_or_default();
    let given = words.filter(|word| !word.eq_ignore_ascii_case("current"));
    let player = (COMMANDS.iter())
        .find(|(known, ..)| *known == name)
        .and_then(|(_, player, ..)| *player);
    player.is_some_and(|place| given.count() <= place)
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

// The section of the help card. The names stand without the prefix, so that the card stays below
// Discord's limit.
pub(super) fn help_section(prefix: &str) -> String {
    let names: Vec<String> = COMMANDS
        .iter()
        .map(|(name, .., aliases)| match aliases {
            [] => (*name).into(),
            _ => format!("{name} ({})", aliases.join(", ")),
        })
        .collect();
    format!(
        "**From Soopy**\nType `{prefix}` before one, such as `{prefix}nw`.\n{}",
        names.join(", ")
    )
}
