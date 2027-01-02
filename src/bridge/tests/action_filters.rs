use super::*;

// Each member in chat or in a guild notification gets a last seen time through Mojang.
pub(super) fn without_last_seen(actions: Vec<Action>) -> Vec<Action> {
    without_saves(actions)
        .into_iter()
        .filter(|action| !matches!(action, Action::Fetch(Fetch::UuidOfName(_))))
        .collect()
}

// The kept state and the player history change with most events, and a test of what members see does
// not look at them.
pub(super) fn without_saves(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| !matches!(action, Action::Save(_) | Action::KeepPlayerHistory(_)))
        .collect()
}

// For a test that looks at the saves too.
pub(super) fn without_player_history(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| !matches!(action, Action::KeepPlayerHistory(_)))
        .collect()
}

// The tag of the one post among the actions whose message ID the core waits for.
pub(super) fn tag_of(actions: &[Action]) -> PostTag {
    let mut tags = actions.iter().filter_map(|action| match action {
        Action::Post { tag, .. } => Some(*tag),
        Action::Alert { tag, .. } => *tag,
        _ => None,
    });
    let tag = tags.next().expect("a post");
    assert_eq!(tags.next(), None, "one post");
    tag
}

// The core makes the tag of each post, so a test of what it posts leaves the tag out.
pub(super) fn untagged(mut actions: Vec<Action>) -> Vec<Action> {
    for action in &mut actions {
        if let Action::Post { tag, .. } | Action::Alert { tag: Some(tag), .. } = action {
            *tag = PostTag::default();
        }
    }
    actions
}

pub(super) fn untagged_post(post: Post) -> Action {
    Action::Post {
        tag: PostTag::default(),
        post,
    }
}

// Discord's answer to the one post among the actions.
pub(super) fn posted(actions: &[Action], message: Option<MessageRef>) -> Event {
    Event::Posted {
        tag: tag_of(actions),
        message,
    }
}

pub(super) fn without_alerts(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| !matches!(action, Action::Alert { .. }))
        .collect()
}

pub(super) fn without_sends(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| !matches!(action, Action::SendInGame(_)))
        .collect()
}

pub(super) fn sends(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::SendInGame(_)))
        .collect()
}

// One tick each second for five seconds, and each tick lets one queued line out.
pub(super) fn sends_over_time(core: &mut Core, actions: Vec<Action>, now: Instant) -> Vec<Action> {
    let mut sent = sends(actions);
    for second in 1..=5 {
        sent.extend(sends(
            core.handle(Event::Tick, now + Duration::from_secs(second)),
        ));
    }
    sent
}

// Hypixel shows each part of a message back, and the next tick, a second later, sends the next part.
pub(super) fn echoed_parts(core: &mut Core, actions: Vec<Action>, now: Instant) -> Vec<Action> {
    let mut sent = sends(actions);
    let mut at = now;
    while let Some(Action::SendInGame(line)) = sent.last()
        && let Some(text) = line.strip_prefix("gc ")
    {
        core.handle(echo(text), at);
        at += Duration::from_secs(1);
        let next = sends(core.handle(Event::Tick, at));
        if next.is_empty() {
            break;
        }
        sent.extend(next);
    }
    sent
}

// Hypixel shows each guild chat line of the bridge account back, which lets the next line go.
pub(super) fn echoed(core: &mut Core, mut actions: Vec<Action>, now: Instant) -> Vec<Action> {
    let echoes: Vec<Event> = actions
        .iter()
        .filter_map(|action| match action {
            Action::SendInGame(line) => line.strip_prefix("gc ").map(echo),
            _ => None,
        })
        .collect();
    for event in echoes {
        actions.extend(core.handle(event, now));
    }
    actions
}

// Hypixel shows each chat line of the bridge account back in its chat. The actions, and then what
// the core does with each line that comes back.
pub(super) fn shown_back(core: &mut Core, mut actions: Vec<Action>, now: Instant) -> Vec<Action> {
    let shown: Vec<Event> = actions
        .iter()
        .filter_map(|action| match action {
            Action::SendInGame(line) => line.strip_prefix("gc ").map(echo).or_else(|| {
                let text = line.strip_prefix("oc ")?;
                Some(super::line(&format!(
                    "Officer > [VIP+] TIDEWATERRRRRRRR [GM]: {text}"
                )))
            }),
            _ => None,
        })
        .collect();
    for event in shown {
        actions.extend(core.handle(event, now));
    }
    actions
}

// One tick each second for five seconds, where Hypixel shows each chat line back at once.
pub(super) fn shown_over_time(core: &mut Core, actions: Vec<Action>, now: Instant) -> Vec<Action> {
    let mut all = shown_back(core, actions, now);
    for second in 1..=5 {
        let at = now + Duration::from_secs(second);
        let actions = core.handle(Event::Tick, at);
        all.extend(shown_back(core, actions, at));
    }
    all
}
