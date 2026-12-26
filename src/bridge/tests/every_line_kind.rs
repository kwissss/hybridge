// A line of each kind, while nothing waits for an answer, does something, or the table says why
// the bridge drops it. So no line goes missing without a trace.
use super::account_leaves::LEFT;
use super::chat_line::{ClassifiedLine, ListLine};
use super::invitations::{INVITATION, OFFLINE_INVITATIONS};
use super::join_requests::REQUEST;
use super::*;

enum Fate {
    // One of its actions.
    Gives(Box<Action>),
    Dropped(&'static str),
}

struct Case {
    text: &'static str,
    colors: &'static [(usize, u32)],
    fate: Fate,
}

fn gives(text: &'static str, action: Action) -> Case {
    Case {
        text,
        colors: &[],
        fate: Fate::Gives(Box::new(action)),
    }
}

fn dropped(text: &'static str, reason: &'static str) -> Case {
    Case {
        text,
        colors: &[],
        fate: Fate::Dropped(reason),
    }
}

// One list makes both the cases and the match, so a kind in the match always has its case. The
// match has no wildcard, so a new kind does not compile until it stands here.
macro_rules! line_kinds {
    ($($kind:pat => $case:expr,)+) => {
        fn cases() -> Vec<Case> {
            vec![$($case),+]
        }

        fn case_of(chat: &Option<ChatLine>) -> Case {
            match chat {
                $($kind => $case,)+
            }
        }
    };
}

line_kinds! {
    None => gives(
        "[MVP+] Lanternmoth joined the lobby!",
        Action::LogUnhandled { line: "[MVP+] Lanternmoth joined the lobby!".into(), count: 1 },
    ),
    Some(ChatLine::Rejected(_)) => gives(
        REPEAT,
        Action::LogUnhandled { line: REPEAT.into(), count: 1 },
    ),
    Some(ChatLine::Message { .. }) => gives(
        "Guild > Steve [Member]: hi",
        chat_post(GUILD_CHANNEL, said_card("Steve", GRAY, &["hi"]), Chat::Guild, 1),
    ),
    Some(ChatLine::GuildNotification { .. }) => gives(
        "[VIP] Steve joined the guild!",
        steve_joined(),
    ),
    Some(ChatLine::JoinRequest { .. }) => gives(REQUEST, Action::Fetch(Fetch::Profiles(STEVE))),
    Some(ChatLine::Invitation(_)) => dropped(
        INVITATION,
        "an account in a guild cannot accept an invitation",
    ),
    Some(ChatLine::OfflineInvitations(_)) => dropped(
        OFFLINE_INVITATIONS,
        "an account in a guild cannot accept an invitation",
    ),
    Some(ChatLine::AccountJoined { .. }) => Case {
        colors: &[(0, MC_GREEN), (11, MC_GOLD), (18, MC_GREEN)],
        ..gives("You joined MyGuild!", Action::SendInGame("g members".into()))
    },
    Some(ChatLine::AccountLeft { .. }) => gives(
        LEFT,
        Action::SetAccountState(AccountState::OutsideGuild),
    ),
    Some(ChatLine::List(
        ListLine::Name(_)
        | ListLine::Rank(_)
        | ListLine::Members(_)
        | ListLine::Total(_)
        | ListLine::Online(_)
        | ListLine::End
    )) => dropped(
        "Total Members: 1",
        "a line of a list whose read ended, such as one after its wait ran out",
    ),
}

#[test]
fn a_line_of_each_kind_does_something_or_has_a_reason_to_be_dropped() {
    for Case { text, colors, fate } in cases() {
        let classified = ClassifiedLine::new(text, colors).expect("a line");
        assert_eq!(
            case_of(&classified.chat).text,
            text,
            "the line is of its kind"
        );
        let (mut core, now) = settled_core_with(knows_steve());
        let event = Event::ChatLine(ChatText {
            text: text.into(),
            colors: colors.to_vec(),
        });
        let actions = core.handle(event, now);
        match fate {
            Fate::Gives(action) => assert!(actions.contains(&action), "{text}: {actions:?}"),
            Fate::Dropped(reason) => assert_eq!(actions, [], "{text}: {reason}"),
        }
    }
}
