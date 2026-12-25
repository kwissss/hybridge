use std::time::Instant;

use serde_json::Value;

use super::commands::level::{LEVEL, level_answer};
use super::commands::profile_lookups::{
    BESTIARY, ESSENCE, FLOOR, KUUDRA, PURSE, TROPHY_FISH, bestiary_answer, essence_answer,
    floor_answer, kuudra_answer, purse_answer, trophy_fish_answer,
};
use super::commands::skyblock::{
    Answer, CATACOMBS, SKILLS, SLAYER, Skill, Slayer, catacombs_answer, skills_answer,
    slayer_answer,
};
use super::commands::{self, Definition, Invocation, Kind};
use super::directory::{Player, Unknown, Waiting};
use super::discord_text::OutsideText;
use super::lookups::{Asking, Profile, Question};
use super::{Action, Caller, CommandAnswer, Core, PlayerUuid, Requester};

// A player's data on their selected profile, for a lookup.
pub struct MemberProfile {
    // As Mojang writes the name.
    pub player: String,
    pub uuid: PlayerUuid,
    pub profile: String,
    // The member's object in Hypixel's profile, which each lookup reads its fields from.
    pub member: Value,
    // The bank that the profile's members share, or None while the profile hides it.
    pub bank: Option<u64>,
}

#[derive(Default)]
pub(super) struct LookupCommands {
    // A typed name goes through the player directory first.
    pub finding: Waiting<(Requester, Lookup)>,
    // With the name as Mojang writes it.
    asking: Asking<(Requester, Lookup, String)>,
}

// The player of a lookup: the caller, or a name that goes through the player directory.
pub(super) enum AskedPlayer {
    Known(Player),
    Named(String),
}

// Only automatic ranks count a player without a profile, as SkyBlock level 0.
pub(super) fn needed<'a>(
    profile: &'a Result<Option<Profile>, String>,
    player: &str,
) -> Result<&'a Profile, String> {
    match profile {
        Ok(Some(profile)) => Ok(profile),
        Ok(None) => Err(format!("{player} has no SkyBlock profile.")),
        Err(text) => Err(text.clone()),
    }
}

// What a lookup answers from the selected profile.
pub enum Lookup {
    Level,
    // One skill, or the skill average.
    Skills(Option<&'static Skill>),
    // One class, or Catacombs.
    Catacombs(Option<&'static str>),
    // One slayer, or the levels of all.
    Slayer(Option<&'static Slayer>),
    Bestiary,
    // A dungeon floor, such as F7 or M7.
    Floor(String),
    Kuudra,
    TrophyFish,
    Essence,
    Purse,
}

impl Lookup {
    fn definition(&self) -> &'static Definition {
        match self {
            Lookup::Level => &LEVEL,
            Lookup::Skills(_) => &SKILLS,
            Lookup::Catacombs(_) => &CATACOMBS,
            Lookup::Slayer(_) => &SLAYER,
            Lookup::Bestiary => &BESTIARY,
            Lookup::Floor(_) => &FLOOR,
            Lookup::Kuudra => &KUUDRA,
            Lookup::TrophyFish => &TROPHY_FISH,
            Lookup::Essence => &ESSENCE,
            Lookup::Purse => &PURSE,
        }
    }

    fn answer(&self, profile: &MemberProfile) -> Answer {
        match self {
            Lookup::Level => level_answer(profile),
            Lookup::Skills(skill) => skills_answer(profile, *skill),
            Lookup::Catacombs(class) => catacombs_answer(profile, *class),
            Lookup::Slayer(slayer) => slayer_answer(profile, *slayer),
            Lookup::Bestiary => bestiary_answer(profile),
            Lookup::Floor(floor) => floor_answer(profile, floor),
            Lookup::Kuudra => kuudra_answer(profile),
            Lookup::TrophyFish => trophy_fish_answer(profile),
            Lookup::Essence => essence_answer(profile),
            Lookup::Purse => purse_answer(profile),
        }
    }
}

impl Core {
    // Without a name, the player is the caller. Err for a member without a link.
    pub(super) fn asked_player(
        &self,
        definition: &Definition,
        argument: Option<String>,
        caller: Caller,
    ) -> Result<AskedPlayer, String> {
        if let Some(name) = argument {
            return Ok(AskedPlayer::Named(name));
        }
        match caller {
            // In the game, the author's lookup already found the author.
            Caller::Game(author) => Ok(AskedPlayer::Known(author)),
            Caller::Discord(member) => (self.links.of_discord(member))
                .map(|link| {
                    AskedPlayer::Known(Player {
                        uuid: link.uuid,
                        name: self.link_name(link),
                    })
                })
                // The slash form works in every channel, and the prefix only in the bridge channels.
                .ok_or_else(|| {
                    // The menu of /floor stands before the player.
                    let before = match definition.arguments.first().map(|first| first.kind) {
                        Some(Kind::Choice(values)) => format!(" {}", values[0]),
                        _ => String::new(),
                    };
                    format!(
                        "Name a player, for example /{}{before} PolarBlunk, or link your Minecraft account with /link.",
                        definition.name
                    )
                }),
        }
    }

    pub(super) fn start_lookup(
        &mut self,
        lookup: Lookup,
        invocation: Invocation,
        now: Instant,
    ) -> Vec<Action> {
        let argument = invocation.argument();
        let requester = invocation.requester;
        let player = match self.asked_player(lookup.definition(), argument, invocation.caller) {
            Ok(player) => player,
            Err(text) => return self.lookup_failure(lookup.definition(), requester, text, now),
        };
        if !self.settings.lookups() {
            let text = "Lookups need a Hypixel API key. Ask an admin to set one.";
            return self.lookup_failure(lookup.definition(), requester, text.into(), now);
        }
        let (wait, requester) = requester.waits(false);
        let mut actions: Vec<Action> = wait.into_iter().collect();
        actions.extend(match player {
            AskedPlayer::Known(own) => self.look_up(requester, lookup, own, now),
            AskedPlayer::Named(player) => {
                self.lookup_commands
                    .finding
                    .push(&player, (requester, lookup));
                self.find_uuid(&player, now)
            }
        });
        actions
    }

    pub(super) fn lookup_found(
        &mut self,
        (requester, lookup): (Requester, Lookup),
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        match found {
            Ok(player) => self.look_up(requester, lookup, player, now),
            Err(unknown) => {
                let text = unknown.text().plain().into();
                self.lookup_answer(requester, lookup, Err(text), now)
            }
        }
    }

    fn look_up(
        &mut self,
        requester: Requester,
        lookup: Lookup,
        Player { uuid, name }: Player,
        now: Instant,
    ) -> Vec<Action> {
        let entry = (requester, lookup, name.plain().to_string());
        self.lookup_commands.asking.push(uuid, entry);
        self.ask_hypixel(Question::Profile(uuid), now)
    }

    // The text comes plain, and the card escapes the names in it.
    pub(super) fn lookup_failure(
        &mut self,
        definition: &Definition,
        requester: Requester,
        text: String,
        now: Instant,
    ) -> Vec<Action> {
        let shown = OutsideText::from(&text).to_string();
        let card = commands::failure_card(definition.title, &shown);
        self.answer(requester, CommandAnswer::new(text, card), now)
    }

    pub(super) fn lookup_answered(
        &mut self,
        uuid: PlayerUuid,
        profile: &Result<Option<Profile>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for (requester, lookup, player) in self.lookup_commands.asking.collect(uuid) {
            let profile = needed(profile, &player).map(|found| MemberProfile {
                player,
                uuid,
                profile: found.name.clone(),
                member: found.member.clone(),
                bank: found.bank,
            });
            actions.extend(self.lookup_answer(requester, lookup, profile, now));
        }
        actions
    }

    fn lookup_answer(
        &mut self,
        requester: Requester,
        lookup: Lookup,
        profile: Result<MemberProfile, String>,
        now: Instant,
    ) -> Vec<Action> {
        match profile.and_then(|profile| lookup.answer(&profile)) {
            Ok((text, card)) => self.answer(requester, CommandAnswer::new(text, card), now),
            Err(text) => self.lookup_failure(lookup.definition(), requester, text, now),
        }
    }
}
