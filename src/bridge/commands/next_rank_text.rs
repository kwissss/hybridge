use std::time::Instant;

use crate::bridge::answer_style::{and_list, duration, thousands};
use crate::bridge::auto_rank_checks::ReadValues;
use crate::bridge::auto_ranks::{Climb, Prospects};
use crate::bridge::bold::{bold, without_bold};
use crate::bridge::cards::unix;
use crate::bridge::coleweight::{meets_place, top};
use crate::bridge::in_game::GameLine;
use crate::bridge::rank_rule::has_conditions;
use crate::bridge::shown_name::ShownName;
use crate::bridge::{Core, Mark, PlayerUuid, Rank};

struct Condition {
    // The member's own value is bold in the line, and the card shows the text without bold.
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
    // For a line of the game that is too long with the short conditions too. It has no room for the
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

fn conditions(prospects: &Prospects, detail: Option<String>) -> Option<(Rank, Vec<Condition>)> {
    let rule = prospects.next()?;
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
        let place = format!("coleweight place {shown} (needs {}", top(lowest));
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
    let conditions = [level, days, experience, place];
    Some((
        rule.rank.clone(),
        conditions.into_iter().flatten().collect(),
    ))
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
        place_detail: Option<String>,
        now: Instant,
    ) -> (String, String) {
        let both = |text: &dyn Fn(&str) -> String| (text(name.plain()), text(&name.to_string()));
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
        let Some((next, conditions)) = conditions(&prospects, place_detail) else {
            let own = self.listed_rank(uuid).cloned().unwrap_or_default();
            let text = |name: &str, rank: &str| {
                format!("{name} has the rank {rank}, and automatic ranks give no higher one.")
            };
            return with_loss((
                text(&bold(name.plain()), &bold(own.as_str())),
                text(&name.to_string(), &own.to_string()),
            ));
        };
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
        let mut lines = vec![format!("{name}'s next rank is {next}.")];
        lines.extend(conditions.iter().map(|condition| {
            let text = without_bold(&condition.text);
            if condition.met {
                format!("{} {text}", self.mark(Mark::Success))
            } else {
                text
            }
        }));
        lines.extend(match given {
            Some(rank) => Some(gets(&rank.to_string())),
            None => loss.map(|loss| loss.discord),
        });
        (line.clone(), lines.join("\n"))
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
            format!("Without a coleweight place in {place}, they lose {rank} {when}.")
        };
        Some(Loss {
            game: text(rank.as_str(), &game),
            short: format!("They may lose {} {game}.", rank.as_str()),
            discord: text(&rank.to_string(), &discord),
        })
    }
}
