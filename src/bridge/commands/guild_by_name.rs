use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

use super::seen::counts;
use super::{Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, Run};
use crate::bridge::answer_style::{duration, noun, plural};
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::calendar::date;
use crate::bridge::failed_reads::FAILURE_COUNTS;
use crate::bridge::guild_api::NamedGuild;
use crate::bridge::lookup_answers::NO_API_KEY;
use crate::bridge::questions::Question;
use crate::bridge::{Action, Cause, CommandAnswer, Core, Fetch, PlayerUuid, Requester, unix};

pub const GUILD_BY_NAME: Definition = Definition {
    other_names: &["g"],
    category: Some(Category::Guild),
    arguments: &[Argument {
        name: "name",
        description: "Guild name",
        max_length: 32,
        required: true,
        kind: Kind::Rest,
    }],
    ..Definition::new(
        "guild",
        "Guild",
        "Show the members and the Guild Master of a guild",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Chat(guild_by_name),
    )
};

// None for a name that no guild has.
type Found = Result<Option<NamedGuild>, String>;

// How long an answer waits for the name of the Guild Master.
const NAME_WAITS: Duration = Duration::from_secs(3);

// Hypixel finds a guild in any case of the letters, so the names are in lowercase here.
#[derive(Default)]
pub(in crate::bridge) struct GuildByNameCommands {
    asking: HashMap<String, Vec<Requester>>,
    // The last answer for each name, with its time. Any member can cause a read, so a failed one
    // counts for a while too.
    answers: HashMap<String, (Instant, Found)>,
    // When the bridge last asked Mojang for the name of a Guild Master.
    names_asked: HashMap<PlayerUuid, Instant>,
    waiting: Vec<WaitsForName>,
}

struct WaitsForName {
    requester: Requester,
    read: Instant,
    guild: NamedGuild,
    master: PlayerUuid,
    until: Instant,
}

fn guild_by_name(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let argument = invocation.argument();
    let requester = invocation.requester;
    let Some(name) = argument else {
        let prefix = core.settings.command_prefix();
        let text = format!("Name a guild, for example {prefix}guild Stone Masons.");
        return core.lookup_failure(&GUILD_BY_NAME, requester, text);
    };
    if !core.settings.lookups() {
        return core.lookup_failure(&GUILD_BY_NAME, requester, NO_API_KEY.into());
    }
    let cause = Cause::command(&GUILD_BY_NAME, &invocation.caller);
    let key = name.to_lowercase();
    let limited = core.is_limited(&Question::GuildByName(name.clone()), now);
    let commands = &mut core.lookup_commands.guild_by_name;
    if let Some((at, found)) = commands.answers.get(&key)
        && counts(*at, found, now)
        && (found.is_ok() || !limited)
    {
        let kept = (*at, found.clone());
        return core.guild_found(requester, kept, now);
    }
    let asking = commands.asking.entry(key).or_default();
    asking.push(requester);
    if asking.len() > 1 {
        return vec![];
    }
    core.ask_hypixel(Question::GuildByName(name), cause, now)
}

// The full years, or a duration in the first year.
fn age(created: SystemTime, now: SystemTime) -> String {
    let (year, month, day) = date(created);
    let (this_year, this_month, this_day) = date(now);
    let birthday_to_come = (this_month, this_day) < (month, day);
    match this_year.saturating_sub(year + u64::from(birthday_to_come)) {
        0 => duration(now.duration_since(created).unwrap_or_default()),
        years => plural(years, "year"),
    }
}

impl Core {
    pub(in crate::bridge) fn guild_by_name_read(
        &mut self,
        name: &str,
        found: Found,
        now: Instant,
    ) -> Vec<Action> {
        let commands = &mut self.lookup_commands.guild_by_name;
        let key = name.to_lowercase();
        (commands.answers).retain(|_, (at, found)| counts(*at, found, now));
        let kept = (now, found);
        commands.answers.insert(key, kept.clone());
        self.guild_by_name_answered(name, &kept, now)
    }

    pub(in crate::bridge) fn guild_by_name_answered(
        &mut self,
        name: &str,
        kept: &(Instant, Found),
        now: Instant,
    ) -> Vec<Action> {
        let asking = &mut self.lookup_commands.guild_by_name.asking;
        let asking = asking.remove(&name.to_lowercase()).unwrap_or_default();
        let mut actions = Vec::new();
        for requester in asking {
            actions.extend(self.guild_found(requester, kept.clone(), now));
        }
        actions
    }

    fn guild_found(
        &mut self,
        requester: Requester,
        (read, found): (Instant, Found),
        now: Instant,
    ) -> Vec<Action> {
        let guild = match found {
            Ok(Some(guild)) => guild,
            Ok(None) => {
                let answer = CommandAnswer::in_game("No guild has that name.".into());
                let age = self.data_age(read, now);
                return self.answer(requester, answer.read_at(age));
            }
            Err(text) => return self.lookup_failure(&GUILD_BY_NAME, requester, text),
        };
        let Some(master) = guild
            .master
            .filter(|master| self.name_of(*master).is_none())
        else {
            return self.show_named_guild(requester, read, &guild, now);
        };
        let commands = &mut self.lookup_commands.guild_by_name;
        (commands.names_asked).retain(|_, at| now.duration_since(*at) < FAILURE_COUNTS);
        let asked = commands.names_asked.get(&master).copied();
        commands.waiting.push(WaitsForName {
            requester,
            read,
            guild,
            master,
            until: asked.unwrap_or(now) + NAME_WAITS,
        });
        if asked.is_some() {
            return vec![];
        }
        commands.names_asked.insert(master, now);
        self.fetch(Fetch::NameOfUuid(master), now)
    }

    // An answer goes out once the name came, its lookup failed, or the wait is over.
    pub(in crate::bridge) fn guild_masters_tick(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for waits in std::mem::take(&mut self.lookup_commands.guild_by_name.waiting) {
            if now < waits.until
                && self.name_of(waits.master).is_none()
                && self.fetches.already_asked(&Fetch::NameOfUuid(waits.master))
            {
                self.lookup_commands.guild_by_name.waiting.push(waits);
                continue;
            }
            actions.extend(self.show_waiting_guild(waits, now));
        }
        actions
    }

    pub(in crate::bridge) fn guild_waits_for_name(&self, master: PlayerUuid) -> bool {
        (self.lookup_commands.guild_by_name.waiting.iter()).any(|waits| waits.master == master)
    }

    // A limit of Mojang holds the lookup of the name back, so the next question asks again.
    pub(in crate::bridge) fn guild_master_limited(
        &mut self,
        master: PlayerUuid,
        now: Instant,
    ) -> Vec<Action> {
        let commands = &mut self.lookup_commands.guild_by_name;
        commands.names_asked.remove(&master);
        let waiting: Vec<_> = (commands.waiting)
            .extract_if(.., |waits| waits.master == master)
            .collect();
        (waiting.into_iter())
            .flat_map(|waits| self.show_waiting_guild(waits, now))
            .collect()
    }

    fn show_waiting_guild(&mut self, waits: WaitsForName, now: Instant) -> Vec<Action> {
        let WaitsForName {
            requester,
            read,
            guild,
            ..
        } = waits;
        self.show_named_guild(requester, read, &guild, now)
    }

    fn show_named_guild(
        &mut self,
        requester: Requester,
        read: Instant,
        guild: &NamedGuild,
        now: Instant,
    ) -> Vec<Action> {
        let mut line = bold(guild.name.plain());
        if let Some(tag) = &guild.tag {
            line.push_str(&format!(" [{}]", tag.plain()));
        }
        line.push_str(&format!(
            " has {} {}",
            bold(guild.members),
            noun(guild.members as u64, "member", "members")
        ));
        if let Some(name) = guild.master.and_then(|master| self.name_of(master)) {
            line.push_str(&format!(", led by {}", bold(name)));
        }
        let post = format!(
            "{}, created <t:{}:R>.",
            on_discord(&line),
            unix(guild.created)
        );
        let age = age(guild.created, self.wall_time(now));
        let answer = CommandAnswer::in_game(format!("{line}, created {age} ago."))
            .posted_as(post)
            .outside();
        let age = self.data_age(read, now);
        self.answer(requester, answer.read_at(age))
    }
}
