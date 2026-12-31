use std::time::{Duration, Instant};

use super::{
    Argument, Category, Definition, GameHelp, Invocation, Kind, Level, OPTIONAL_PLAYER_OR_MENTION,
    Run, failure_card,
};
use crate::bridge::cards::GREEN;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::inactivity::{LONGEST_REASON, NoticeChange, OfficerNotice};
use crate::bridge::mentions::mention;
use crate::bridge::{Action, Caller, Card, CommandAnswer, Core, Link, Requester};

pub const INACTIVITY: Definition = Definition {
    category: Some(Category::Guild),
    // With the prefix, the reason takes the rest of the message, so no player can follow it.
    game_help: Some(GameHelp {
        arguments: " <duration> [reason]",
        description: "Tell the officers you're away",
    }),
    arguments: &[
        Argument {
            name: "duration",
            description: "How long, for example 3 days or 2 weeks",
            max_length: 32,
            required: true,
            kind: Kind::DurationAndRest,
        },
        Argument {
            name: "reason",
            description: "Why you are away",
            max_length: LONGEST_REASON,
            required: false,
            kind: Kind::Text,
        },
        OPTIONAL_PLAYER_OR_MENTION,
    ],
    ..Definition::new(
        "inactivity",
        "Inactivity notice",
        "Tell the officers you're away, or as an officer set a player's notice",
        Level::Everyone,
        Duration::from_secs(10),
        Run::Private(inactivity),
    )
};

fn inactivity(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let argument = |index: usize| {
        let text = invocation
            .arguments
            .get(index)
            .map_or("", |text| text.trim());
        text.to_string()
    };
    let (length, reason, player) = (argument(0), argument(1), argument(2));
    let link = link_of(core, &invocation.caller);
    if let Caller::Discord(member) = invocation.caller
        && !player.is_empty()
        && mention(&player) != Some(member)
    {
        if invocation.level >= Level::Officer {
            // An officer can correct a name at once, or go on with the next player.
            core.end_cooldown(&invocation.caller, INACTIVITY.name);
            let notice = OfficerNotice {
                officer: member,
                officer_name: invocation.display_name,
                requester: invocation.requester,
                length,
                reason,
            };
            return set_for(core, &player, notice, now);
        }
        // Without a lookup, because every member can ask.
        if link.is_none() || core.link_of_player(&player) != link.as_ref() {
            let refusal = Err("Only officers can set another player's notice.".into());
            return answer(core, invocation.requester, INACTIVITY.title, refusal);
        }
    }
    let changed = core.set_inactivity(link, None, &length, &reason, now);
    answer(core, invocation.requester, INACTIVITY.title, changed)
}

fn set_for(core: &mut Core, player: &str, notice: OfficerNotice, now: Instant) -> Vec<Action> {
    let Some(member) = mention(player) else {
        return core.find_notice_player(player, notice, now);
    };
    let Some(link) = core.links.of_discord(member) else {
        let text =
            format!("<@{member}> has no linked Minecraft account. Link it with /forcelink first.");
        let card = CommandAnswer::on_discord(failure_card(INACTIVITY.title, &text));
        return core.answer(notice.requester, card.private());
    };
    let player = core.player_of_link(link);
    core.notice_player_found(notice, Ok(player), now)
}

pub(super) fn link_of(core: &Core, caller: &Caller) -> Option<Link> {
    match caller {
        Caller::Discord(member) => core.links.of_discord(*member),
        Caller::Game(author) => core.link_of_uuid(author.uuid),
    }
    .cloned()
}

pub(in crate::bridge) fn answer(
    core: &mut Core,
    requester: Requester,
    title: &str,
    changed: Result<NoticeChange, String>,
) -> Vec<Action> {
    let (answer, actions) = match changed {
        Ok(changed) => (
            CommandAnswer::new(changed.line, Card::titled(title, &changed.text, GREEN)),
            changed.actions,
        ),
        Err(text) => {
            let card = failure_card(title, &OutsideText::from(&text).to_string());
            (CommandAnswer::new(text, card), Vec::new())
        }
    };
    let mut all = core.answer(requester, answer.private());
    all.extend(actions);
    all
}
