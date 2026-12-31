// A line of each kind, while nothing waits for an answer, does something, or the table says why
// the bridge drops it. So no line goes missing without a trace.
use super::account_leaves::LEFT;
use super::chat_line::ListLine;
use super::invitations::{INVITATION, OFFLINE_INVITATIONS};
use super::join_requests::REQUEST;
use super::*;

enum Fate {
    // Each of them is one of the line's actions. Together they show the line's kind.
    Gives(Vec<Action>),
    // A line of no kind would be logged, so no action shows that the bridge knows the line.
    Dropped(&'static str),
}

const MUTED: &str = "Your mute will expire in 6d 23h 59m";

struct Case {
    text: &'static str,
    colors: &'static [(usize, u32)],
    fate: Fate,
}

fn gives(text: &'static str, actions: Vec<Action>) -> Case {
    Case {
        text,
        colors: &[],
        fate: Fate::Gives(actions),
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
// match only has to compile: it has no wildcard, so a new kind fails the build until it stands
// here.
macro_rules! line_kinds {
    ($($kind:pat => $case:expr,)+) => {
        fn cases() -> Vec<Case> {
            vec![$($case),+]
        }

        const _: fn(Option<ChatLine>) = |kind| match kind {
            $($kind => (),)+
        };
    };
}

line_kinds! {
    None => gives(
        "[MVP+] Lanternmoth joined the lobby!",
        vec![Action::LogUnhandled {
            line: "[MVP+] Lanternmoth joined the lobby!".into(),
            count: 1,
        }],
    ),
    Some(ChatLine::Rejected(_)) => gives(
        MUTED,
        vec![
            Action::LogUnhandled { line: MUTED.into(), count: 1 },
            Action::SetAccountState(AccountState::Muted),
        ],
    ),
    Some(ChatLine::Message { .. }) => gives(
        "Guild > Steve [Member]: hi",
        vec![chat_post(GUILD_CHANNEL, said_card("Steve", GRAY, &["hi"]), Chat::Guild, 1)],
    ),
    Some(ChatLine::GuildNotification { .. }) => gives(
        "[VIP] Steve joined the guild!",
        vec![steve_joined()],
    ),
    Some(ChatLine::JoinRequest { .. }) => gives(
        REQUEST,
        vec![Action::Fetch(Fetch::Profiles(STEVE))],
    ),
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
        ..gives("You joined MyGuild!", vec![Action::SendInGame("g members".into())])
    },
    Some(ChatLine::AccountLeft { .. }) => gives(
        LEFT,
        vec![Action::SetAccountState(AccountState::OutsideGuild)],
    ),
    Some(ChatLine::MessagePrivacySet { .. }) => dropped(
        "Private Message Privacy is now set to Max!",
        "the answer to a click of a run that is over",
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
        let (mut core, now) = settled_core_with(knows_steve());
        let event = Event::ChatLine(ChatText {
            text: text.into(),
            colors: colors.to_vec(),
            sender: None,
        });
        let actions = untagged(core.handle(event, now));
        match fate {
            Fate::Gives(expected) => {
                for action in expected {
                    assert!(actions.contains(&action), "{text}: {actions:?}");
                }
            }
            Fate::Dropped(reason) => assert_eq!(actions, [], "{text}: {reason}"),
        }
    }
}
