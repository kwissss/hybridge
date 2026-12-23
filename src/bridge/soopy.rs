use std::time::{Duration, Instant};

use serde_json::Value;

use super::commands::RETRY;
use super::commands::run::{cooldown_owner, without_padding};
use super::fetch_queue::{Fetch, Fetched, unavailable};
use super::{Action, Caller, CommandAnswer, CooldownOwner, Core, Requester};

// All the Soopy commands of one player share it, because an outside service answers them. It is as
// long as a request can take, and the answer cuts it to RETRY.
const COOLDOWN: Duration = Duration::from_secs(10);

// An item, a mob, or a guild can have a name of several words.
const ANY: usize = usize::MAX;

// The SkyBlock commands of https://soopy.dev/commands/list, each with the number of its arguments
// without `current`, which picks the current profile, and with its aliases. Its other commands
// stay out: the bridge account would repeat any text from the web in guild chat, and Hypixel could
// mute it. The list gives `catacomb` to `sblvl` too.
const COMMANDS: [(&str, usize, &[&str]); 50] = [
    ("nw", 1, &["networth"]),
    ("skills", 1, &[]),
    ("skilllevel", 2, &["sl"]),
    ("skillaverage", 1, &["sa"]),
    ("overflowskills", 1, &["oskills"]),
    ("overflowskillaverage", 1, &["osa"]),
    ("skill", 3, &[]),
    ("calcskill", 2, &[]),
    ("sblvl", 1, &["skyblocklevel", "sblevel"]),
    ("dungeon", 1, &["catacombs", "catacomb", "cata"]),
    ("currdungeon", 1, &["dungeonteam", "dungeonsteam"]),
    ("classaverage", 1, &["ca"]),
    ("secrets", 1, &[]),
    ("floorstats", 2, &[]),
    ("runstillcata", 3, &[]),
    ("runstillclassaverage", 3, &["rtca"]),
    ("runstillclassaverageoverflow", 3, &["rtcao"]),
    ("runstillclasslvl", 5, &[]),
    ("kuudra", 1, &[]),
    ("slayer", 1, &[]),
    ("dojo", 1, &[]),
    ("faction", 1, &[]),
    ("bestiary", 1, &[]),
    ("trophyfishes", ANY, &["trophyfish"]),
    ("hotm", 1, &[]),
    ("powder", 1, &[]),
    ("gemstones", 1, &[]),
    ("nucleus", 1, &[]),
    ("chevent", 1, &["chevents"]),
    ("collection", ANY, &["coll"]),
    ("sack", ANY, &[]),
    ("essence", 1, &[]),
    ("kills", ANY, &[]),
    ("deaths", ANY, &[]),
    ("pet", 1, &[]),
    ("weight", 1, &[]),
    ("bank", 1, &["purse", "coins"]),
    ("ehp", 2, &[]),
    ("auctions", 1, &["ah"]),
    ("bazzar", ANY, &["bz"]),
    ("lowestbin", ANY, &["bin"]),
    ("mayor", 0, &[]),
    ("nextmayor", 0, &[]),
    ("guild", ANY, &[]),
    ("guildof", 1, &[]),
    ("lbpos", 3, &[]),
    ("stathistory", 2, &[]),
    ("irlworth", 1, &[]),
    ("whatdoing", 1, &["stalk"]),
    ("timesinceapiupdated", 1, &[]),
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
        let mut words = without_padding(line.strip_prefix(self.settings.soopy_prefix())?)
            .split(char::is_whitespace);
        let typed = words.next()?;
        let (name, most, _) = COMMANDS.iter().find(|(name, _, aliases)| {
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
        let command = words.collect::<Vec<_>>().join(" ");
        (command.chars().count() <= LONGEST_COMMAND).then_some(command)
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
        self.start_cooldown(caller, "soopy", RETRY, now);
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
        self.start_cooldown(caller, "soopy", COOLDOWN, now);
        let asked = (fetch.clone(), requester, cooldown_owner(caller));
        self.soopy.asked.push(asked);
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
            .flat_map(|(_, requester, owner)| {
                self.cooldowns.insert((owner, "soopy"), now + RETRY);
                let answer = CommandAnswer::in_game(line.clone()).outside();
                self.answer(requester, answer, now)
            })
            .collect()
    }
}

// Whether Soopy answers the command about the player who asks, because it names no other.
fn needs_own_name(command: &str) -> bool {
    let mut words = command.split(' ');
    let name = words.next().unwrap_or_default();
    let given = words.filter(|word| !word.eq_ignore_ascii_case("current"));
    let before_player = match name {
        "bazzar" | "calcskill" | "chevent" | "ehp" | "guild" | "irlworth" | "lowestbin"
        | "mayor" | "nextmayor" | "skill" => return false,
        "skilllevel" => 1,
        _ => 0,
    };
    given.count() <= before_player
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
        .map(|(name, _, aliases)| match aliases {
            [] => (*name).into(),
            _ => format!("{name} ({})", aliases.join(", ")),
        })
        .collect();
    format!(
        "**From Soopy**\nType `{prefix}` before one, such as `{prefix}nw`.\n{}",
        names.join(", ")
    )
}
