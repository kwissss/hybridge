use std::time::Instant;

use super::chips::{AMOUNT, chips, count, same_answer, stake};
use super::fun::refused;
use super::player_commands::PlayerCommand;
use super::{Definition, Invocation, PLAYER};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::directory::Player;
use crate::bridge::lookup_answers::AskedPlayer;
use crate::bridge::member_list::Membership;
use crate::bridge::{Action, Cause, Core, Requester};

pub const PAY: Definition = chips(
    "pay",
    &[],
    "Pay",
    "Give some of your chips to a guild member",
    &[PLAYER, AMOUNT],
    pay,
);

fn pay(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let (from, chips) = match stake(core, &invocation, 1) {
        Ok(found) => found,
        Err(why) => {
            return refused(core, invocation, |prefix| {
                why.hint(prefix, "pay PolarBlunk")
            });
        }
    };
    // The amount comes after the name, so the name is there.
    let name = invocation.argument().unwrap_or_default();
    let cause = Cause::command(&PAY, &invocation.caller);
    core.run_player_command(
        &PAY,
        invocation.requester,
        AskedPlayer::Named(name),
        PlayerCommand::Pay { from, chips },
        cause,
        now,
    )
}

impl Core {
    // The lookup of the name can take a while, so this checks the balance again.
    pub(super) fn pay_player(
        &mut self,
        requester: Requester,
        from: &Player,
        to: &Player,
        chips: u64,
    ) -> Vec<Action> {
        if from.uuid == to.uuid {
            return self.lookup_failure(&PAY, requester, "You can't pay yourself.".into());
        }
        if self.membership(to.uuid) == Membership::Outside {
            let text = format!("{} isn't in the guild.", to.name.plain());
            return self.lookup_failure(&PAY, requester, text);
        }
        let Some((balance, save)) = self.move_chips(from.uuid, to.uuid, chips) else {
            let has = count(self.chips.balance(from.uuid));
            let text = format!("{} only has {has}.", from.name.plain());
            return self.lookup_failure(&PAY, requester, text);
        };
        let line = format!(
            "{} paid {} {}, and now has {}.",
            bold(from.name.plain()),
            bold(to.name.plain()),
            bold(count(chips)),
            thousands(balance)
        );
        let mut actions = vec![save];
        actions.extend(self.answer(requester, same_answer(PAY.title, line)));
        actions
    }
}
