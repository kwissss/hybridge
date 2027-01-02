use std::time::Instant;

use super::coleweight_top::COLEWEIGHT_TOP;
use super::player_commands::PlayerCommand;
use super::{
    CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, OPTIONAL_PLAYER, Run, Switch,
    failure_card,
};
use crate::bridge::answer_style::{decimals, plural, thousands};
use crate::bridge::asking::Asking;
use crate::bridge::bold::bold;
use crate::bridge::cards::GREEN;
use crate::bridge::coleweight::{Coleweight, Reading, no_answer};
use crate::bridge::coleweight_gains::{Gain, WEEK};
use crate::bridge::directory::Player;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::{Action, Card, CommandAnswer, Core, Key, PlayerUuid, Requester, Settings};

pub const COLEWEIGHT: Definition = Definition {
    aliases: &["cw"],
    category: Some(Category::SkyBlock),
    arguments: &[OPTIONAL_PLAYER],
    second_words: &[
        ("top", &COLEWEIGHT_TOP),
        ("week", &COLEWEIGHT_TOP),
        ("month", &COLEWEIGHT_TOP),
    ],
    switch: Some(Switch {
        key: Key::Coleweight,
        is_on: Settings::coleweight,
    }),
    ..Definition::new(
        "coleweight",
        "Coleweight",
        "Show a player's Coleweight",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Answer(coleweight),
    )
};

#[derive(Default)]
pub(in crate::bridge) struct ColeweightCommands {
    asking: Asking<(Requester, Player)>,
}

fn coleweight(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    core.start_player_command(
        &COLEWEIGHT,
        invocation,
        PlayerCommand::Coleweight,
        false,
        now,
    )
}

fn answer(Player { uuid, name }: &Player, read: &Coleweight, gain: Option<Gain>) -> CommandAnswer {
    let place = thousands(u64::from(read.place));
    let percentile = decimals(read.percentile);
    let profile = OutsideText::from(&read.profile);
    let short_weight = if read.weight < 100.0 {
        read.weight
    } else {
        read.weight.round()
    };
    let weight = decimals(short_weight);
    let gained = gain.as_ref().and_then(|gain| {
        let amount = decimals(gain.amount);
        let days = plural(gain.days.into(), "day");
        (amount != "0").then(|| format!(", {} in {days}", bold(format!("+{amount}"))))
    });
    // Near the top, the place alone says how good it is.
    let top = (read.percentile >= 1.0).then(|| format!(", top {}", bold(format!("{percentile}%"))));
    let line = format!(
        "{} ({}) has {} Coleweight ({}{}){}.",
        bold(name.plain()),
        profile.plain(),
        bold(weight),
        bold(format!("#{place}")),
        top.unwrap_or_default(),
        gained.unwrap_or_default()
    );
    let fact = |name: &str, value: String| (name.to_string(), value);
    let mut facts = vec![
        fact("Coleweight", decimals(read.weight)),
        fact("Coleweight place", place),
        fact("Leaderboard", format!("top {percentile}%")),
        fact("Experience", decimals(read.experience)),
        fact("Powder", decimals(read.powder)),
        fact("Collections", decimals(read.collections)),
        fact("Rest", decimals(read.rest)),
        fact("Profile", profile.to_string()),
    ];
    facts.extend(gain.map(|gain| {
        let days = plural(gain.days.into(), "day");
        fact(&format!("Gain in {days}"), decimals(gain.amount))
    }));
    let title = vec![format!("**{name}**")];
    let card = Card::in_depth(GREEN, Some(*uuid), title, Vec::new()).with_facts(facts);
    CommandAnswer::new(line, card)
}

impl Core {
    pub(super) fn coleweight_of(
        &mut self,
        requester: Requester,
        player: Player,
        now: Instant,
    ) -> Vec<Action> {
        let uuid = player.uuid;
        self.coleweight_commands
            .asking
            .push(uuid, (requester, player));
        self.ask_coleweight(uuid, now)
    }

    pub(in crate::bridge) fn coleweight_shown(
        &mut self,
        uuid: PlayerUuid,
        reading: &Reading,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for (requester, player) in self.coleweight_commands.asking.collect(uuid) {
            let failure = match reading {
                Reading::Good(read) => {
                    let gain = self.member_gain(uuid, WEEK);
                    actions.extend(self.answer(requester, answer(&player, read, gain)));
                    continue;
                }
                Reading::Hidden => format!(
                    "{}'s SkyBlock API is hidden, so there's no Coleweight.",
                    player.name.plain()
                ),
                Reading::Refused => {
                    // The line names no domain, because Hypixel punishes advertising.
                    let line = format!(
                        "The Coleweight service has no Coleweight for {}.",
                        player.name.plain()
                    );
                    let text = format!("ninjune.dev has no Coleweight for {}.", player.name);
                    let card = failure_card(COLEWEIGHT.title, &text);
                    actions.extend(self.answer(requester, CommandAnswer::new(line, card)));
                    continue;
                }
                Reading::Failed => (self.switched_off(&COLEWEIGHT)).unwrap_or_else(no_answer),
            };
            actions.extend(self.lookup_failure(&COLEWEIGHT, requester, failure));
        }
        actions
    }
}
