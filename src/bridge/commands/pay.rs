use std::time::Instant;

use super::chips::{AMOUNT, NoStake, bold_count, chips_command, same_answer, stake};
use super::fun::refused;
use super::player_commands::PlayerCommand;
use super::{CORRECTION_COOLDOWN, Definition, Invocation, PLAYER, failure_card};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::directory::Player;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::lookup_answers::AskedPlayer;
use crate::bridge::{Action, Cause, CommandAnswer, Core, Requester};

pub const PAY: Definition = Definition {
    cooldown: CORRECTION_COOLDOWN,
    ..chips_command(
        "pay",
        &[],
        "Pay",
        "Give some of your chips to another player",
        &[PLAYER, AMOUNT],
        pay,
    )
};

const USAGE: &str = "pay PolarBlunk";

fn pay(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let (from, chips) = match stake(core, &invocation, 1) {
        Ok(found) => found,
        Err(why) => {
            return refused(core, invocation, |prefix| why.hint(prefix, USAGE));
        }
    };
    // The game shows nothing while a payment waits, so the payer can type it again and would pay
    // twice.
    if core.player_commands.payment_waits(from.uuid) {
        return refused(core, invocation, |_| {
            ", your last payment is still on its way. Try again in a minute.".into()
        });
    }
    // The amount comes after the player, so the player is there.
    let to = (invocation.named_player()).unwrap_or_else(|| AskedPlayer::Named(String::new()));
    let cause = Cause::command(&PAY, &invocation.caller);
    core.run_player_command(
        &PAY,
        invocation.requester,
        to,
        PlayerCommand::Pay { from, chips },
        cause,
        now,
    )
}

impl Core {
    // The lookup of the name can take a while, so this checks the switch and the balance again.
    pub(super) fn pay_player(
        &mut self,
        requester: Requester,
        from: &Player,
        to: &Player,
        chips: u64,
    ) -> Vec<Action> {
        if let Some(off) = self.switched_off(&PAY) {
            return self.lookup_failure(&PAY, requester, off);
        }
        if from.uuid == to.uuid {
            return self.lookup_failure(&PAY, requester, "You can't pay yourself.".into());
        }
        // Until the login names the bridge account, any player could be it.
        if self.bridge_account.uuid().is_none() {
            let text = "You can't pay anyone until the bridge account is logged in.".into();
            return self.lookup_failure(&PAY, requester, text);
        }
        // It never bets, so the chips would be out of play.
        if self.bridge_account.is(to.uuid) {
            let text = "You can't pay the bridge account.".into();
            return self.lookup_failure(&PAY, requester, text);
        }
        let Some((balance, save)) = self.move_chips(from.uuid, to.uuid, chips) else {
            let why = NoStake::too_few(self, from);
            let text = |prefix: &str| format!("{}{}", from.name.plain(), why.hint(prefix, USAGE));
            let line = text(self.settings.command_prefix());
            let card = failure_card(PAY.title, &OutsideText::from(text("/")).to_string());
            return self.answer(requester, CommandAnswer::new(line, card));
        };
        let line = format!(
            "{} paid {} {}, and now has {}.",
            bold(from.name.plain()),
            bold(to.name.plain()),
            bold_count(chips),
            thousands(balance)
        );
        let mut actions = vec![save];
        actions.extend(self.answer(requester, same_answer(PAY.title, line)));
        actions
    }
}
