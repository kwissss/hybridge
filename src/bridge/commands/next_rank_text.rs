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
use crate::bridge::{Chat, Core, Mark, PlayerUuid, Rank};

struct Condition {
    // The member's own value is bold in the line, and the card shows the text without bold.
    text: String,
    // For a line of the game that is too long with the whole text.
    short: Option<String>,
    met: bool,
}

// What a running grace period takes from the member.
struct Loss {
    game: String,
    // For a line of the game that is too long with the short conditions too. It has no room for the
    // condition, and a member who has the place back keeps the rank, so it says "may".
    short: String,
    discord: String,
}

// The number that a member has of the number that a rule asks for.
fn condition(
    least: Option<u32>,
    value: Option<u64>,
    written: impl Fn(String) -> String,
) -> Option<Condition> {
    let least = u64::from(least?);
    let shown = value.map_or_else(|| "unknown".into(), |value| bold(thousands(value)));
    Some(Condition {
        text: written(format!("{shown} of {}", thousands(least))),
        short: None,
        met: value.is_some_and(|value| value >= least),
    })
}

fn conditions(prospects: &Prospects, detail: Option<String>) -> Option<(Rank, Vec<Condition>)> {
    let rule = prospects.next()?;
    let level = condition(rule.level, prospects.level, |count| {
        format!("SkyBlock level {count}")
    });
    let days = condition(rule.days, prospects.days, |count| {
        format!("{count} days in the guild")
    });
    let experience = condition(rule.experience, prospects.experience, |count| {
        format!("{count} guild experience in 7 days")
    });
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
            met: meets_place(prospects.place, lowest),
        }
    });
    let conditions = [level, days, experience, place];
    Some((
        rule.rank.clone(),
        conditions.into_iter().flatten().collect(),
    ))
}

fn game_list(conditions: &[Condition], short: bool) -> String {
    let texts: Vec<&str> = (conditions.iter())
        .map(|one| one.short.as_deref().filter(|_| short).unwrap_or(&one.text))
        .collect();
    and_list(&texts)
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
        let loss = self.rank_loss_forms(uuid, now);
        let with_loss = |(line, card): (String, String)| match &loss {
            Some(loss) => (
                format!("{line} {}", loss.game),
                format!("{card}\n{}", loss.discord),
            ),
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
            && let Some(rule) =
                (self.unplaced(&self.auto_ranks.rules)).find(|rule| has_conditions(rule))
        {
            return with_loss(self.unknown_next_rank(name, &rule.rank));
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
        let game_line = |short, short_loss| {
            let mut line = format!(
                "{}'s next rank is {}, with {}.",
                bold(name.plain()),
                bold(next.as_str()),
                game_list(&conditions, short)
            );
            if let Some(rank) = &given {
                line.push_str(&format!(" {}", gets(rank.as_str())));
            } else if let Some(loss) = &loss {
                let text = if short_loss { &loss.short } else { &loss.game };
                line.push_str(&format!(" {text}"));
            }
            line
        };
        let room = GameLine::room(Chat::Guild.chat_prefix());
        let too_long = |line: &str| {
            GameLine::chat_text_length(&without_bold(line), self.settings.filtered_words()) > room
        };
        let mut line = game_line(false, false);
        if too_long(&line) {
            line = game_line(true, false);
        }
        if too_long(&line) {
            line = game_line(true, true);
        }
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
        (line, lines.join("\n"))
    }

    // For a member above whom a rank can be that the member list does not name.
    fn unknown_next_rank(&self, name: &ShownName, unplaced: &Rank) -> (String, String) {
        let text = |name: &str, rank: &str| {
            if self.settings.lookups() {
                format!(
                    "Hybridge couldn't read the guild's ranks, so {name}'s next rank isn't known. \
                     Try again in 5 minutes."
                )
            } else {
                format!(
                    "Nobody holds {rank}, so Hybridge can't tell if it's {name}'s next rank. Ask \
                     an officer."
                )
            }
        };
        (
            text(name.plain(), unplaced.as_str()),
            text(&name.to_string(), &unplaced.to_string()),
        )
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
