use std::time::{Duration, Instant};

use super::{Category, Definition, Invocation, Level, Run, failure_card};
use crate::bridge::answer_style::plural;
use crate::bridge::cards::GREEN;
use crate::bridge::components::grouped;
use crate::bridge::last_seen::Presence;
use crate::bridge::{Action, Card, CommandAnswer, Core, Mark};

pub const LIST: Definition = Definition {
    name: "list",
    aliases: &[],
    title: "Guild Members",
    description: "List every guild member by rank",
    category: Some(Category::Guild),
    game_help: None,
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    run: Run::Discord(list),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub(super) const NOT_READ: &str =
    "The bridge has not read the member list yet. Try again in a minute.";

pub(super) const COMMANDS: &[Definition] = &[LIST];

// The list that the bridge keeps, so the command adds no request to Hypixel.
fn list(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    if !core.member_list_known() {
        let card = failure_card(LIST.title, NOT_READ);
        return core.answer(
            invocation.requester,
            CommandAnswer::on_discord(card).private(),
        );
    }
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    let mut online = 0;
    let members = core.members_by_rank();
    let total = members.len();
    for member in members {
        let heading = format!(
            "### {}",
            member
                .rank
                .map_or_else(|| "Rank not known yet".into(), ToString::to_string)
        );
        if groups.last().is_none_or(|(last, _)| *last != heading) {
            groups.push((heading, Vec::new()));
        }
        let presence = member.uuid.map(|uuid| core.presence(uuid));
        let shown = match presence {
            Some(Presence::Online) => {
                online += 1;
                format!("{} {}", core.mark(Mark::Online), member.name)
            }
            _ => member.name.to_string(),
        };
        groups.last_mut().expect("pushed above").1.push(shown);
    }
    let counted = plural(total as u64, "member");
    let summary = format!("## {}\n{counted}, {online} online.", LIST.title);
    let names = grouped(&groups, summary.len());
    let card = Card::new(GREEN, None, vec![summary, names], Vec::new());
    core.answer(invocation.requester, CommandAnswer::on_discord(card))
}
