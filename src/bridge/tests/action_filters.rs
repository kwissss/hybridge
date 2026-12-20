use super::*;

// Each member in chat or in a guild notification gets a last seen time through Mojang.
pub(super) fn without_last_seen(actions: Vec<Action>) -> Vec<Action> {
    without_saves(actions)
        .into_iter()
        .filter(|action| !matches!(action, Action::Fetch(Fetch::UuidOfName(_))))
        .collect()
}

// The kept state changes with most events, and a test of what members see does not look at it.
pub(super) fn without_saves(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| !matches!(action, Action::Save(_)))
        .collect()
}

// The tag of the one post among the actions whose message ID the core waits for.
pub(super) fn tag_of(actions: &[Action]) -> PostTag {
    let mut tags = actions.iter().filter_map(|action| match action {
        Action::Post { tag, .. } => Some(*tag),
        _ => None,
    });
    let tag = tags.next().expect("a post");
    assert_eq!(tags.next(), None, "one post");
    tag
}

// The core makes the tag of each post, so a test of what it posts leaves the tag out.
pub(super) fn untagged(mut actions: Vec<Action>) -> Vec<Action> {
    for action in &mut actions {
        if let Action::Post { tag, .. } = action {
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
        .filter(|action| !matches!(action, Action::SendInGame(_) | Action::SentFromQueue { .. }))
        .collect()
}

pub(super) fn sends(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::SendInGame(_)))
        .collect()
}

// The send queue lets one line out each second.
pub(super) fn sends_over_time(core: &mut Core, actions: Vec<Action>, now: Instant) -> Vec<Action> {
    let mut sent = sends(actions);
    for second in 1..=5 {
        sent.extend(sends(
            core.handle(Event::Tick, now + Duration::from_secs(second)),
        ));
    }
    sent
}

// The end of a guild command in flight only links traces, so a test of what members see drops
// it.
pub(super) fn without_ends(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| !matches!(action, Action::InFlightEnded { .. }))
        .collect()
}
