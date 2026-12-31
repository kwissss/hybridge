use std::time::Instant;

use super::failure_card;
use super::top::TOP;
use crate::bridge::answer_style::thousands;
use crate::bridge::cards::GREEN;
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::guild_data::{GuildDataState, guild_data_note, old_guild_data_note};
use crate::bridge::hypixel_answers::Asked;
use crate::bridge::{Action, Caller, Card, Cause, CommandAnswer, Core, Requester};

const NO_KEY: &str =
    "Guild experience in 7 days needs a Hypixel key. The person who hosts the bridge can set one.";
const NOT_IN_GUILD: &str = "The bridge account isn't in a guild.";
const SHOWN: usize = 10;

impl Core {
    // The members with the most guild experience in the 7 days of the guild data. The cache of
    // the lookups decides if the data is too old, as for a page that shows it.
    pub(super) fn start_top_week(
        &mut self,
        requester: Requester,
        caller: &Caller,
        now: Instant,
    ) -> Vec<Action> {
        if let Some(text) = self.no_guild_experience() {
            let answer = CommandAnswer::on_discord(failure_card(TOP.title, text)).private();
            return self.answer(requester, answer);
        }
        if self.guild_data.failed_lately(now) {
            let answer =
                CommandAnswer::on_discord(self.top_week_card(self.guild_data.state(), None));
            return self.answer(requester, answer);
        }
        let (wait, requester) = requester.waits(false);
        // Before the read, because a cached answer comes at once.
        self.top_week_asked.push(requester);
        let mut actions: Vec<Action> = wait.into_iter().collect();
        actions.extend(self.ask_guild_data(Asked::BySomebody, Cause::TopWeek(caller.into()), now));
        actions
    }

    // Why no read can give the guild experience.
    pub(super) fn no_guild_experience(&self) -> Option<&'static str> {
        if !self.settings.lookups() {
            Some(NO_KEY)
        } else if self.bridge_account.uuid().is_none() {
            Some(NOT_CONNECTED)
        } else if self.bridge_account.outside_guild() {
            Some(NOT_IN_GUILD)
        } else {
            None
        }
    }

    // The read of the guild data ended, also when it failed or a limit holds it back.
    pub(in crate::bridge) fn answer_top_week(
        &mut self,
        state: GuildDataState,
        limit: Option<&str>,
    ) -> Vec<Action> {
        if self.top_week_asked.is_empty() {
            return vec![];
        }
        let card = self.top_week_card(state, limit);
        std::mem::take(&mut self.top_week_asked)
            .into_iter()
            .flat_map(|requester| self.answer(requester, CommandAnswer::on_discord(card.clone())))
            .collect()
    }

    fn top_week_card(&self, state: GuildDataState, limit: Option<&str>) -> Card {
        if let Some(why) = state.waiting_with(limit) {
            return failure_card(TOP.title, self.members_refusal().unwrap_or(why));
        }
        let read = self.guild_data.last();
        let mut members: Vec<_> = (read.iter())
            .filter_map(|read| read.guild.as_ref())
            .flat_map(|guild| &guild.members)
            .filter(|(_, member)| member.experience > 0)
            .map(|(uuid, member)| (member.experience, self.shown_name(uuid)))
            .collect();
        members.sort_by(|(most, a), (least, b)| {
            least.cmp(most).then_with(|| a.plain().cmp(b.plain()))
        });
        let total: u64 = members.iter().map(|(experience, _)| experience).sum();
        let mut lines = vec![if total == 0 {
            "Nobody earned guild experience in 7 days.".into()
        } else {
            format!(
                "The guild earned {} guild experience in 7 days.",
                thousands(total)
            )
        }];
        for (place, (experience, name)) in (1..=SHOWN).zip(&members) {
            lines.push(format!("{place}. {name} · {}", thousands(*experience)));
        }
        if members.len() > SHOWN {
            lines.push(format!("and {} more.", members.len() - SHOWN));
        }
        lines.extend(read.map(|read| {
            let at = self.wall_time(read.at);
            match state {
                GuildDataState::Old(_) => old_guild_data_note(at),
                _ => guild_data_note(at),
            }
        }));
        Card::titled(TOP.title, &lines.join("\n"), GREEN)
    }
}
