use super::*;

// The same role sync as a member's sync in a sync run, which Event::MemberSynced answers.
pub(super) fn in_run(mut action: Action) -> Action {
    if let Action::SyncRoles(MemberSync { in_run, .. }) = &mut action {
        *in_run = true;
    }
    action
}

// Discord's answer to this role sync, with the result of each role.
pub(super) fn role_answer(job: &Action, result: impl Fn(u64) -> RoleResult) -> Event {
    let Action::SyncRoles(MemberSync {
        server,
        member,
        add,
        remove,
        in_run,
        ..
    }) = job
    else {
        panic!("not a role sync: {job:?}");
    };
    let answers = |roles: &[NonZeroU64]| {
        (roles.iter())
            .map(|&role| (role, result(role.get())))
            .collect()
    };
    Event::MemberSynced {
        server: *server,
        member: *member,
        in_run: *in_run,
        outcome: SyncOutcome::Answered {
            given: answers(add),
            taken: answers(remove),
            nickname: NicknameResult::Done,
        },
    }
}

pub(super) fn confirmed(job: &Action) -> Event {
    role_answer(job, |_| RoleResult::Done)
}

// Discord's answer to a sync of only the nickname.
pub(super) fn renamed(member: NonZeroU64, in_run: bool, nickname: NicknameResult) -> Event {
    Event::MemberSynced {
        server: Some(SERVER),
        member,
        in_run,
        outcome: SyncOutcome::Answered {
            given: Vec::new(),
            taken: Vec::new(),
            nickname,
        },
    }
}

// A role sync that leaves before the core knows the bridge's server.
pub(super) fn without_server(mut action: Action) -> Action {
    if let Action::SyncRoles(MemberSync { server, .. }) = &mut action {
        *server = None;
    }
    action
}

// A role sync whose rename does not go to a member with one of these roles.
pub(super) fn keeping_name(mut action: Action, roles: &[u64]) -> Action {
    if let Action::SyncRoles(MemberSync {
        roles_keeping_name, ..
    }) = &mut action
    {
        *roles_keeping_name = (roles.iter())
            .map(|&role| NonZeroU64::new(role).unwrap())
            .collect();
    }
    action
}
