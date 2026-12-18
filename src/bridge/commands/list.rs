use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, Run, failure_embed};
use crate::bridge::components::grouped;
use crate::bridge::embeds::{GREEN, escaped};
use crate::bridge::last_seen::Presence;
use crate::bridge::{Action, Card, Core, Requester, Response};

pub const LIST: Definition = Definition {
    name: "list",
    aliases: &[],
    title: "Guild Members",
    description: "List every guild member by rank",
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    run: Run::Discord(list),
};

pub(super) const COMMANDS: &[Definition] = &[LIST];

// The list that the bridge keeps, so the command adds no request to Hypixel.
fn list(core: &mut Core, invocation: Invocation, _now: Instant) -> Vec<Action> {
    let Requester::Slash(interaction, _) = invocation.requester else {
        return vec![];
    };
    if !core.roster_known() {
        core.want_roster();
        return vec![Action::Respond {
            interaction,
            response: Response::Embed {
                embed: failure_embed(
                    LIST.title,
                    "The bridge has not read the member list yet. Try again in a minute.",
                ),
                ephemeral: true,
            },
        }];
    }
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    let mut online = 0;
    let members = core.roster_by_rank();
    let total = members.len();
    for (name, rank) in members {
        let heading = format!("### {}", rank.as_deref().unwrap_or("Rank not known yet"));
        if groups.last().is_none_or(|(last, _)| *last != heading) {
            groups.push((heading, Vec::new()));
        }
        let shown = match core.presence(name) {
            Presence::Online => {
                online += 1;
                format!("**{}**", escaped(name))
            }
            Presence::Seen(_) | Presence::NotSeen => escaped(name),
        };
        groups.last_mut().expect("pushed above").1.push(shown);
    }
    let summary = format!("## {}\n{total} members, {online} online.", LIST.title);
    let names = grouped(&groups, summary.len());
    vec![Action::Respond {
        interaction,
        response: Response::Card(Card::new(GREEN, None, vec![summary, names], Vec::new())),
    }]
}
