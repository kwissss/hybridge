use std::num::NonZeroU64;
use std::time::SystemTime;

use super::answer_style::{decimals, thousands};
use super::cards::unix;
use super::coleweight::no_answer;
use super::commands::coleweight::COLEWEIGHT;
use super::commands::skyblock::skill_average;
use super::discord_text::OutsideText;
use super::guild_minimums::{LevelAnswer, PlaceAnswer};
use super::join_checks::{FoundColeweight, FoundLevel, Wanted};
use super::lookup_answers::NO_API_KEY;
use super::player_api::Profile;
use super::requirement_lines::{RequirementLine, asked_level, asked_place, level_line, place_line};
use super::{Core, Mark, PlayerUuid, Settings};

const STILL_LOOKING: &str = "still looking it up";

// What the card shows of the player's best profile.
#[derive(Clone)]
pub struct Progress {
    pub level: u64,
    // None while the player's skills API is off.
    skill_average: Option<f64>,
}

impl Progress {
    pub(super) fn of(profile: &Profile) -> Self {
        Self {
            level: profile.level,
            skill_average: skill_average(&profile.member),
        }
    }
}

// The guild's requirements when the card goes out, which a late answer is compared with too. With
// one of them, the card shows only what they ask for.
#[derive(Clone, Copy)]
struct Requirements {
    // 0 without one.
    level: u16,
    place: Option<u32>,
}

impl Requirements {
    fn of(settings: &Settings) -> Self {
        Self {
            level: settings.min_level(),
            place: settings.max_coleweight_place(),
        }
    }

    fn show_level(self) -> bool {
        self.level > 0 || self.place.is_none()
    }

    fn show_place(self) -> bool {
        self.place.is_some() || self.level == 0
    }
}

impl Settings {
    pub(super) fn card_reads_level(&self) -> bool {
        self.lookups() && Requirements::of(self).show_level()
    }

    pub(super) fn card_reads_place(&self) -> bool {
        self.coleweight() && Requirements::of(self).show_place()
    }
}

struct Line {
    text: String,
    // The answer is still on its way.
    waits: bool,
}

// The lines of the card that are not its heading.
pub(super) struct Facts {
    requirements: Requirements,
    level: Option<Line>,
    coleweight: Option<Line>,
    skill_average: Option<String>,
    // When Hypixel gave the level.
    read_at: Option<SystemTime>,
    link: String,
    // Why the player is banned, or why the bans could not be checked.
    ban: Option<String>,
    // What needs more attention than the facts.
    below: Vec<String>,
}

// An officer who denied the request, and when.
#[derive(Clone, Copy)]
pub(super) struct Denial {
    pub(super) by: NonZeroU64,
    pub(super) at: SystemTime,
}

impl Denial {
    pub(super) fn small_line(self) -> String {
        format!("-# Denied by <@{}> <t:{}:R>", self.by, unix(self.at))
    }
}

impl Facts {
    // Only the card of an open request says that an answer is on its way.
    pub(super) fn sections(
        &self,
        heading: String,
        open: bool,
        denial: Option<Denial>,
    ) -> Vec<String> {
        let mut lines = vec![heading];
        let answers = [&self.level, &self.coleweight].into_iter().flatten();
        lines.extend(
            answers
                .filter(|line| open || !line.waits)
                .map(|line| line.text.clone()),
        );
        lines.extend(self.skill_average.clone());
        lines.extend(self.ban.clone());
        lines.push(match (denial, self.read_at) {
            (Some(denial), _) => denial.small_line(),
            (None, Some(at)) => format!("-# {} · Updated <t:{}:R>", self.link, unix(at)),
            (None, None) => format!("-# {}", self.link),
        });
        let below = (!self.below.is_empty()).then(|| self.below.join("\n"));
        [lines.join("\n")].into_iter().chain(below).collect()
    }

    // Whether the card waited for this answer and now shows it.
    pub(super) fn late_level(&mut self, core: &Core, level: &FoundLevel) -> bool {
        let waits = self.level.as_ref().is_some_and(|line| line.waits);
        if waits {
            self.show_level(core, level);
        }
        waits
    }

    pub(super) fn late_coleweight(&mut self, core: &Core, read: &FoundColeweight) -> bool {
        let waits = self.coleweight.as_ref().is_some_and(|line| line.waits);
        if waits {
            self.show_coleweight(core, read);
        }
        waits
    }

    // Whether the card changes by the ban.
    pub(super) fn banned(&mut self, core: &Core, uuid: PlayerUuid, reason: &str) -> bool {
        let link = core.link_text(Some(uuid));
        let ban = core.ban_line(&Ok(Some(reason.into())));
        let changes = self.link != link || self.ban != ban;
        self.link = link;
        self.ban = ban;
        changes
    }

    fn show_level(&mut self, core: &Core, level: &FoundLevel) {
        let why = (level.as_ref().err()).map_or(String::new(), |text| escaped(text));
        let found = (level.as_ref()).map(|read| read.found.as_ref().map(|progress| progress.level));
        let asked = LevelAnswer::of(self.requirements.level.into(), found);
        let text = match level_line(&asked, &why) {
            Some(line) => core.marked(line),
            None => {
                let value = match found {
                    Ok(Some(level)) => thousands(level),
                    Ok(None) => "no SkyBlock profile".into(),
                    Err(_) => format!("not checked. {why}"),
                };
                let average =
                    (level.as_ref().ok()).and_then(|read| read.found.as_ref()?.skill_average);
                self.skill_average =
                    average.map(|average| format!("**Skill average** · {average:.1}"));
                format!("**SkyBlock level** · {value}")
            }
        };
        self.level = Some(Line { text, waits: false });
        self.read_at = (level.as_ref().ok()).map(|read| core.wall_time(read.at));
    }

    fn show_coleweight(&mut self, core: &Core, read: &FoundColeweight) {
        let why = || {
            let failed = read
                .as_ref()
                .err()
                .map_or(String::new(), |text| escaped(text));
            core.switched_off(&COLEWEIGHT).unwrap_or(failed)
        };
        let asked = PlaceAnswer::of(self.requirements.place, read);
        let text = match place_line(&asked, &why()) {
            Some(line) => core.marked(line),
            None => {
                let value = match read {
                    Ok(Some(read)) => {
                        let place = thousands(read.place.into());
                        format!("{} (#{place})", decimals(read.weight))
                    }
                    Ok(None) => "SkyBlock API is hidden".into(),
                    Err(_) => format!("not checked. {}", why()),
                };
                format!("**Coleweight** · {value}")
            }
        };
        self.coleweight = Some(Line { text, waits: false });
    }
}

fn escaped(text: &str) -> String {
    OutsideText::from(text).to_string()
}

impl Core {
    pub(super) fn join_facts(
        &self,
        uuid: Option<PlayerUuid>,
        ban: &Result<Option<String>, String>,
        level: Wanted<FoundLevel>,
        coleweight: Wanted<FoundColeweight>,
        below: Vec<String>,
    ) -> Facts {
        let requirements = Requirements::of(&self.settings);
        let mut facts = Facts {
            requirements,
            level: None,
            coleweight: None,
            skill_average: None,
            read_at: None,
            link: self.link_text(uuid),
            ban: self.ban_line(ban),
            below,
        };
        let waiting = |text: String| Some(Line { text, waits: true });
        if requirements.show_level() {
            match level {
                Wanted::Found(level) => facts.show_level(self, &level),
                Wanted::ToAsk | Wanted::Asked => {
                    facts.level = waiting(match requirements.level {
                        0 => format!("**SkyBlock level** · {STILL_LOOKING}"),
                        min => format!("⏳ {} ({STILL_LOOKING})", asked_level(min.into())),
                    });
                }
                // Without a key, only a requirement has a line.
                Wanted::NotLookedUp if requirements.level > 0 => {
                    facts.show_level(self, &Err(NO_API_KEY.into()));
                }
                Wanted::NotLookedUp => {}
            }
        }
        if requirements.show_place() {
            match coleweight {
                Wanted::Found(read) => facts.show_coleweight(self, &read),
                Wanted::ToAsk | Wanted::Asked => {
                    facts.coleweight = waiting(match requirements.place {
                        None => format!("**Coleweight** · {STILL_LOOKING}"),
                        Some(lowest) => format!("⏳ {} ({STILL_LOOKING})", asked_place(lowest)),
                    });
                }
                // While Coleweight is off, only a requirement has a line.
                Wanted::NotLookedUp if requirements.place.is_some() => {
                    facts.show_coleweight(self, &Err(no_answer()));
                }
                Wanted::NotLookedUp => {}
            }
        }
        facts
    }

    pub(super) fn marked(&self, (mark, text): RequirementLine) -> String {
        format!("{} {text}", self.mark(mark))
    }

    fn link_text(&self, uuid: Option<PlayerUuid>) -> String {
        match uuid.and_then(|uuid| self.link_of_uuid(uuid)) {
            Some(linked) => format!("Linked to <@{}>", linked.discord),
            None => "Not linked to a Discord account".into(),
        }
    }

    fn ban_line(&self, ban: &Result<Option<String>, String>) -> Option<String> {
        match ban {
            Ok(None) => None,
            Ok(Some(reason)) => Some(format!(
                "{} **Banned** · {}",
                self.mark(Mark::Banned),
                escaped(reason)
            )),
            Err(text) => Some(format!(
                "{} Couldn't check the bans. {}",
                self.mark(Mark::Warning),
                escaped(text)
            )),
        }
    }

    pub(super) fn waitlist_line(&self, uuid: Option<PlayerUuid>, player: &str) -> Option<String> {
        // Someone with an offer passes nobody.
        if !self.waitlist_open() || uuid.is_some_and(|uuid| self.holds_offer(uuid)) {
            return None;
        }
        let player = escaped(player);
        if let Some(place) = uuid.and_then(|uuid| self.queue_place(uuid)) {
            return Some(format!("⏳ {player} is number {place} on the waitlist."));
        }
        let but = match self.queued_members().len() {
            0 if self.offers_hold_slots() => {
                ". The free slots are reserved for players with an offer.".into()
            }
            0 => return None,
            1 => ", but 1 player is waiting.".to_string(),
            count => format!(", but {count} players are waiting."),
        };
        Some(format!("⏳ {player} isn't on the waitlist{but}"))
    }
}
