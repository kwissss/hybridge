use std::time::Instant;

use super::next_rank::Sources;
use crate::bridge::answer_style::{and_list, decimals, duration, noun, thousands};
use crate::bridge::auto_rank_checks::ReadValues;
use crate::bridge::auto_ranks::{Climb, Prospects};
use crate::bridge::bold::{bold, without_bold};
use crate::bridge::cards::unix;
use crate::bridge::coleweight::{Reading, meets_place, top};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::guild_minimums::{LevelAnswer, PlaceAnswer};
use crate::bridge::in_game::GameLine;
use crate::bridge::rank_rule::{RankRule, has_conditions};
use crate::bridge::requirement_lines::{count_line, level_line, place_line_with};
use crate::bridge::shown_name::ShownName;
use crate::bridge::{Core, PlayerUuid, Rank};

// A condition of the next rank in the line of the game.
struct Condition {
    // The member's own value is bold.
    text: String,
    // For a line of the game that is too long with the whole text.
    short: Option<String>,
    // For a line of the game that is still too long without the conditions that the member meets.
    shortest: String,
    met: bool,
}

#[derive(Clone, Copy)]
enum Length {
    Whole,
    Short,
    Shortest,
}

// What a running grace period takes from the member.
struct Loss {
    game: String,
    // For a line of the game that does not fit twice with the long text. It has no room for the
    // condition, and a member who has the place back keeps the rank, so it says "may".
    short: String,
    discord: String,
}

// The number that a member has of the number that a rule asks for. Only the shortest text goes
// without `span`, the words on the time that the number is about.
fn condition(
    least: Option<u32>,
    value: Option<u64>,
    written: impl Fn(String) -> String,
    span: &str,
) -> Option<Condition> {
    let least = u64::from(least?);
    let shown = value.map_or_else(|| "unknown".into(), |value| bold(thousands(value)));
    let shortest = written(format!("{shown} of {}", thousands(least)));
    Some(Condition {
        text: format!("{shortest}{span}"),
        short: None,
        shortest,
        met: value.is_some_and(|value| value >= least),
    })
}

fn conditions(rule: &RankRule, prospects: &Prospects, detail: Option<String>) -> Vec<Condition> {
    let level = condition(
        rule.level,
        prospects.level,
        |count| format!("SkyBlock level {count}"),
        "",
    );
    let days = condition(
        rule.days,
        prospects.days,
        |count| format!("{count} days"),
        " in the guild",
    );
    let experience = condition(
        rule.experience,
        prospects.experience,
        |count| format!("{count} guild experience"),
        " in 7 days",
    );
    let place = rule.global_place.map(|lowest| {
        let shown = (prospects.place)
            .map_or_else(|| "unknown".into(), |place| bold(thousands(place.into())));
        let place = format!("Coleweight place {shown} (needs {}", top(lowest));
        Condition {
            text: match detail {
                Some(detail) => format!("{place}{detail})"),
                None => format!("{place})"),
            },
            short: Some(format!("{place})")),
            shortest: format!("{place})"),
            met: meets_place(prospects.place, lowest),
        }
    });
    [level, days, experience, place]
        .into_iter()
        .flatten()
        .collect()
}

// The list after the rank, or nothing for a line that leaves out every condition.
fn game_list(conditions: &[&Condition], length: Length) -> String {
    if conditions.is_empty() {
        return String::new();
    }
    let texts: Vec<&str> = (conditions.iter())
        .map(|one| match length {
            Length::Whole => &one.text,
            Length::Short => one.short.as_ref().unwrap_or(&one.text),
            Length::Shortest => &one.shortest,
        })
        .map(String::as_str)
        .collect();
    format!(", with {}", and_list(&texts))
}

impl Core {
    // The line for the game and the text for Discord, which escapes the names.
    pub(super) fn next_rank_forms(
        &self,
        uuid: PlayerUuid,
        name: &ShownName,
        read: &ReadValues,
        given: Option<Rank>,
        sources: &Sources,
        now: Instant,
    ) -> (String, String) {
        let shown = format!("**{name}**");
        let both = |text: &dyn Fn(&str) -> String| (text(name.plain()), text(&shown));
        let fits =
            |line: &str| GameLine::fits_twice(&without_bold(line), self.settings.filtered_words());
        let loss = self.rank_loss_forms(uuid, now);
        let with_loss = |(line, card): (String, String)| match &loss {
            Some(loss) => {
                let whole = format!("{line} {}", loss.game);
                let line = match fits(&whole) {
                    true => whole,
                    false => format!("{line} {}", loss.short),
                };
                (line, format!("{card}\n{}", loss.discord))
            }
            None => (line, card),
        };
        let prospects = match self.checked_climb(uuid, read, now) {
            None | Some(Climb::Unchanged) => {
                return both(&|name| format!("Automatic ranks don't change {name}'s rank."));
            }
            Some(Climb::Held) => {
                return with_loss(both(&|name| {
                    format!("{name} was demoted, so the officers decide on their next rank.")
                }));
            }
            Some(Climb::Rises(prospects)) => prospects,
        };
        // An unknown rank can lie below the next one that the bridge knows.
        if (given.is_none() || prospects.next().is_none())
            && self.unplaced(&self.auto_ranks.rules).any(has_conditions)
        {
            return with_loss(both(&|name| {
                format!(
                    "Hybridge couldn't read the guild's ranks, so {name}'s next rank isn't known. \
                     Try again in 5 minutes."
                )
            }));
        }
        let Some(rule) = prospects.next() else {
            let own = self.listed_rank(uuid).cloned().unwrap_or_default();
            let text = |name: &str, rank: &str| {
                format!("{name} has the rank {rank}, and automatic ranks give no higher one.")
            };
            return with_loss((
                text(&bold(name.plain()), &bold(own.as_str())),
                text(&shown, &format!("**{own}**")),
            ));
        };
        let next = &rule.rank;
        let conditions = conditions(rule, &prospects, self.place_detail(sources));
        let gets = |rank: &str| format!("They get {rank} now.");
        let game_line = |(conditions, length, short_loss): (&[&Condition], Length, bool)| {
            let mut line = format!(
                "{}'s next rank is {}{}.",
                bold(name.plain()),
                bold(next.as_str()),
                game_list(conditions, length)
            );
            if let Some(rank) = &given {
                line.push_str(&format!(" {}", gets(rank.as_str())));
            } else if let Some(loss) = &loss {
                let text = if short_loss { &loss.short } else { &loss.game };
                line.push_str(&format!(" {text}"));
            }
            line
        };
        let all: Vec<&Condition> = conditions.iter().collect();
        // A member asks what is missing, so what they already have is worth the least.
        let missing: Vec<&Condition> = conditions.iter().filter(|one| !one.met).collect();
        let forms = [
            (all.as_slice(), Length::Whole, false),
            (&all, Length::Short, false),
            (&all, Length::Short, true),
            (&missing, Length::Whole, true),
            (&missing, Length::Short, true),
            (&missing, Length::Shortest, true),
        ]
        .map(game_line);
        let [.., shortest] = &forms;
        let line = forms.iter().find(|line| fits(line)).unwrap_or(shortest);
        let mut lines = vec![format!("{shown}'s next rank is **{next}**.")];
        lines.extend(self.condition_lines(rule, &prospects, sources));
        lines.extend(match given {
            Some(rank) => Some(gets(&rank.to_string())),
            None => loss.map(|loss| loss.discord),
        });
        (line.clone(), lines.join("\n"))
    }

    // What the game says after the place that the rank needs.
    fn place_detail(&self, sources: &Sources) -> Option<String> {
        match &sources.reading {
            _ if !self.settings.coleweight() => Some(", Coleweight is off".into()),
            Some(Reading::Hidden) => Some(", SkyBlock API hidden".into()),
            _ => (sources.missing)
                .map(|missing| format!(" and {} more Coleweight", decimals(missing))),
        }
    }

    // The conditions of the next rank on the card.
    fn condition_lines(
        &self,
        rule: &RankRule,
        prospects: &Prospects,
        sources: &Sources,
    ) -> Vec<String> {
        let escaped = |why: &str| OutsideText::from(why).to_string();
        let level = LevelAnswer::of(rule.level.unwrap_or(0), sources.level.as_ref().copied());
        let why = sources.level.as_ref().err();
        let level = level_line(&level, &why.map_or_else(String::new, |why| escaped(why)));
        let why =
            (self.members_refusal()).map_or_else(|| escaped(&sources.no_guild_data), String::from);
        let days = rule.days.map(|least| {
            let days = noun(least.into(), "day", "days");
            let asked = format!("{} {days} in the guild", thousands(least.into()));
            count_line(asked, least, prospects.days, &why)
        });
        let experience = rule.experience.map(|least| {
            let asked = format!("{} guild experience in 7 days", thousands(least.into()));
            count_line(asked, least, prospects.experience, &why)
        });
        // A place that came before Coleweight went off doesn't count.
        let reading = (sources.reading.as_ref())
            .filter(|_| self.settings.coleweight())
            .unwrap_or(&Reading::Failed);
        let place = place_line_with(
            &PlaceAnswer::of(rule.global_place, &reading.found()),
            sources.missing,
            &self.no_place_reason(reading),
        );
        [level, days, experience, place]
            .into_iter()
            .flatten()
            .map(|line| self.marked(line))
            .collect()
    }

    fn rank_loss_forms(&self, uuid: PlayerUuid, now: Instant) -> Option<Loss> {
        let grace = self.rank_records.grace(uuid)?;
        let (rank, place) = (&grace.rank, top(grace.place));
        let left = grace.until.duration_since(self.wall_time(now)).ok();
        let (game, discord) = match left.filter(|left| !left.is_zero()) {
            Some(left) => (
                format!("in {}", duration(left)),
                format!("<t:{}:R>", unix(grace.until)),
            ),
            None => {
                let when = match self.demotion_waits(grace) {
                    true => "once Hybridge knows the guild's ranks",
                    false => "with the next daily run",
                };
                (when.into(), when.into())
            }
        };
        let text = |rank: &str, when: &str| {
            format!("Without a Coleweight place in {place}, they lose {rank} {when}.")
        };
        Some(Loss {
            game: text(rank.as_str(), &game),
            short: format!("They may lose {} {game}.", rank.as_str()),
            discord: text(&rank.to_string(), &discord),
        })
    }
}
