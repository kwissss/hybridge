use tracing::{info, warn};
use twilight_gateway::Intents;
use twilight_http::Client;
use twilight_model::gateway::{CloseCode, CloseFrame};
use twilight_model::oauth::ApplicationFlags;

use super::http::{Error, read_answer};
use super::members::{flags_of, has_members_intent};
use super::retries::retried;
use crate::telemetry;

const NEEDED: Intents = Intents::GUILDS
    .union(Intents::GUILD_MESSAGES)
    .union(Intents::GUILD_MESSAGE_REACTIONS)
    .union(Intents::MESSAGE_CONTENT);

pub(super) async fn login_intents(client: &Client) -> Intents {
    // The answer holds until the next restart, so one failed read must not decide it.
    let read = || async {
        flags_of(retried(|| read_answer(client, client.current_user_application())).await?)
    };
    from_flags(match read().await {
        // `retried` tries only a failed request again.
        Err(Error::Answer(_) | Error::Text(_)) => read().await,
        flags => flags,
    })
}

// Discord closes the gateway for good on a login that asks for a privileged intent whose switch is
// off, so the bridge asks for the optional one only when the application's flags show it.
pub(super) fn from_flags(flags: Result<ApplicationFlags, Error>) -> Intents {
    match flags {
        Ok(flags) if has_members_intent(flags) => {
            info!("logging in to Discord with the Server Members intent");
            NEEDED | Intents::GUILD_MEMBERS
        }
        Ok(_) => {
            info!("logging in to Discord without the Server Members intent, which is off");
            NEEDED
        }
        Err(err) => {
            telemetry::warn_failed!(
                err,
                "cannot read the Discord application's flags, so the login goes without the \
                Server Members intent"
            );
            NEEDED
        }
    }
}

// The intents of another login after Discord closed the gateway for good, if one can help. The
// switch can go off after the flags were read, also while the bridge runs.
pub(super) fn after_close(intents: Intents, close: Option<&CloseFrame<'_>>) -> Option<Intents> {
    let refused = CloseCode::try_from(close?.code) == Ok(CloseCode::DisallowedIntents);
    if !refused || !intents.contains(Intents::GUILD_MEMBERS) {
        return None;
    }
    warn!("Discord refused the intents, so the bridge logs in without the Server Members intent");
    Some(intents - Intents::GUILD_MEMBERS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_asks_for_the_server_members_intent_only_when_the_flags_show_it() {
        let without = Intents::GUILDS
            | Intents::GUILD_MESSAGES
            | Intents::GUILD_MESSAGE_REACTIONS
            | Intents::MESSAGE_CONTENT;
        let with = without | Intents::GUILD_MEMBERS;
        let cases = [
            (Ok(ApplicationFlags::GATEWAY_GUILD_MEMBERS), with),
            (Ok(ApplicationFlags::GATEWAY_GUILD_MEMBERS_LIMITED), with),
            (Ok(ApplicationFlags::GATEWAY_MESSAGE_CONTENT), without),
            (Ok(ApplicationFlags::empty()), without),
            (Err("no answer".into()), without),
        ];
        for (flags, expected) in cases {
            let case = format!("{flags:?}");
            assert_eq!(from_flags(flags), expected, "{case}");
        }
    }

    #[test]
    fn only_a_refusal_of_the_server_members_intent_brings_another_login() {
        let without = Intents::GUILDS
            | Intents::GUILD_MESSAGES
            | Intents::GUILD_MESSAGE_REACTIONS
            | Intents::MESSAGE_CONTENT;
        let with = without | Intents::GUILD_MEMBERS;
        let refused = CloseFrame::new(4014, "Disallowed intent(s).");
        let wrong_token = CloseFrame::new(4004, "Authentication failed.");
        let cases = [
            (with, Some(&refused), Some(without)),
            (without, Some(&refused), None),
            (with, Some(&wrong_token), None),
            (with, None, None),
        ];
        for (intents, close, expected) in cases {
            assert_eq!(
                after_close(intents, close),
                expected,
                "{intents:?} {close:?}"
            );
        }
    }
}
