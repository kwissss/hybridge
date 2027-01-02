use std::time::{Duration, Instant};

use super::grouped_names::{Group, members_card};
use super::{Category, Definition, Invocation, Level, Run, failure_card};
use crate::bridge::answer_style::plural;
use crate::bridge::last_seen::Presence;
use crate::bridge::{Action, CommandAnswer, Core, Mark};

pub const LIST: Definition = Definition {
    category: Some(Category::Guild),
    ..Definition::new(
        "list",
        "Guild Members",
        "List every guild member by rank",
        Level::Everyone,
        Duration::from_secs(10),
        Run::Discord(list),
    )
};

pub(super) const NOT_READ: &str =
    "The bridge has not read the member list yet. Try again in a minute.";

// The list that the bridge keeps, so the command adds no request to Hypixel.
fn list(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    if !core.member_list_known() {
        let card = failure_card(LIST.title, NOT_READ);
        return core.answer(
            invocation.requester,
            CommandAnswer::on_discord(card).private(),
        );
    }
    let dot = core.mark(Mark::Online);
    let members = core.members_by_rank();
    let total = plural(members.len() as u64, "member");
    let mut online = 0;
    let mut ranks: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for member in members {
        let rank = (member.rank).map_or_else(|| "Rank not known yet".into(), ToString::to_string);
        if ranks.last().is_none_or(|(last, _)| *last != rank) {
            ranks.push((rank, Vec::new()));
        }
        let unmarked = member.name.to_string();
        let presence = member.uuid.map(|uuid| core.presence(uuid));
        let shown = match presence {
            Some(Presence::Online) => {
                online += 1;
                format!("{dot}**{unmarked}**")
            }
            _ => unmarked.clone(),
        };
        let (_, names) = ranks.last_mut().expect("pushed above");
        names.push((shown, unmarked));
    }
    let (shown, unmarked): (Vec<Group>, Vec<Group>) = (ranks.into_iter())
        .map(|(rank, names)| {
            let (shown, unmarked) = names.into_iter().unzip();
            (
                Group::counted(&rank, shown),
                Group::counted(&rank, unmarked),
            )
        })
        .unzip();
    let card = members_card(
        format!("**{total}**"),
        &shown,
        Some(&unmarked),
        core.listed_guild().as_ref(),
        &format!("{online} online"),
    );
    core.answer(invocation.requester, CommandAnswer::on_discord(card))
}
