use std::time::Instant;

use super::{CORRECTION_COOLDOWN, Definition, Invocation, Level, OPTIONAL_PLAYER, Run, Switch};
use crate::bridge::answer_style::{decimals, thousands};
use crate::bridge::cards::GREEN;
use crate::bridge::coleweight::{Coleweight, Reading, no_answer};
use crate::bridge::directory::{Player, Unknown, Waiting};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::lookup_answers::AskedPlayer;
use crate::bridge::lookups::Asking;
use crate::bridge::{Action, Card, CommandAnswer, Core, Key, PlayerUuid, Requester, Settings};

pub const COLEWEIGHT: Definition = Definition {
    name: "coleweight",
    aliases: &["cw"],
    title: "Coleweight",
    description: "Show a player's coleweight",
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[OPTIONAL_PLAYER],
    run: Run::Answer(coleweight),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: Some(Switch {
        key: Key::Coleweight,
        is_on: Settings::coleweight,
    }),
};

pub(super) const COMMANDS: &[Definition] = &[COLEWEIGHT];

#[derive(Default)]
pub(in crate::bridge) struct ColeweightCommands {
    // A typed name goes through the player directory first.
    pub(in crate::bridge) finding: Waiting<Requester>,
    asking: Asking<(Requester, Player)>,
}

fn coleweight(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let argument = invocation.argument();
    let requester = invocation.requester;
    let asked = match core.asked_player(&COLEWEIGHT, argument, invocation.caller) {
        Ok(asked) => asked,
        Err(text) => return core.lookup_failure(&COLEWEIGHT, requester, text),
    };
    let (wait, requester) = requester.waits(false);
    let mut actions: Vec<Action> = wait.into_iter().collect();
    actions.extend(match asked {
        AskedPlayer::Known(player) => core.coleweight_of(requester, player, now),
        AskedPlayer::Named(name) => {
            core.coleweight_commands.finding.push(&name, requester);
            core.find_uuid(&name, now)
        }
    });
    actions
}

fn answer(Player { uuid, name }: &Player, read: &Coleweight) -> CommandAnswer {
    let weight = decimals(read.weight);
    let place = thousands(u64::from(read.place));
    let percentile = decimals(read.percentile);
    let line = format!(
        "{} has {weight} coleweight, at global place {place}, in the top {percentile}% of the \
         leaderboard.",
        name.plain()
    );
    let fact = |name: &str, value: String| (name.to_string(), value);
    let facts = vec![
        fact("Coleweight", weight),
        fact("Global place", place),
        fact("Leaderboard", format!("top {percentile}%")),
        fact("Experience", decimals(read.experience)),
        fact("Powder", decimals(read.powder)),
        fact("Collections", decimals(read.collections)),
        fact("Rest", decimals(read.rest)),
        fact("Profile", OutsideText::from(&read.profile).to_string()),
    ];
    let title = vec![format!("**{name}**")];
    let card = Card::in_depth(GREEN, Some(*uuid), title, Vec::new()).with_facts(facts);
    CommandAnswer::new(line, card)
}

impl Core {
    pub(in crate::bridge) fn coleweight_found(
        &mut self,
        requester: Requester,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        match found {
            Ok(player) => self.coleweight_of(requester, player, now),
            Err(unknown) => {
                self.lookup_failure(&COLEWEIGHT, requester, unknown.text().plain().into())
            }
        }
    }

    fn coleweight_of(&mut self, requester: Requester, player: Player, now: Instant) -> Vec<Action> {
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
                    actions.extend(self.answer(requester, answer(&player, read)));
                    continue;
                }
                Reading::Hidden => format!(
                    "{}'s SkyBlock API is hidden, so there's no coleweight. Turn on Skills and \
                     Collections in the SkyBlock Menu under Settings, API Settings, then try again.",
                    player.name.plain()
                ),
                Reading::Failed => (self.switched_off(&COLEWEIGHT)).unwrap_or_else(no_answer),
            };
            actions.extend(self.lookup_failure(&COLEWEIGHT, requester, failure));
        }
        actions
    }
}
