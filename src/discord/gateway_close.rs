use twilight_model::gateway::{CloseCode, CloseFrame};

// The intent switches must match the Discord bot steps of docs/setup.md.
pub(super) fn fatal_close(frame: Option<&CloseFrame<'_>>) -> String {
    let Some(frame) = frame else {
        return "the Discord gateway closed for good".to_owned();
    };
    let code = frame.code;
    match CloseCode::try_from(code) {
        Ok(CloseCode::AuthenticationFailed) => {
            format!("Discord refused the bot token (close code {code}), check the Discord token")
        }
        // Hybridge builds the intents, so no portal switch fixes an invalid value.
        Ok(CloseCode::InvalidIntents) => format!(
            "Hybridge sent Discord intents that are not valid (close code {code}). This is a bug \
            in Hybridge."
        ),
        Ok(CloseCode::DisallowedIntents) => format!(
            "Discord refused the bot's intents (close code {code}). On the Bot page of the \
            Discord Developer Portal, under \"Privileged Gateway Intents\", turn on the Message \
            Content intent."
        ),
        _ => format!(
            "the Discord gateway closed for good with close code {code}: {}",
            frame.reason
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(code: u16, reason: &'static str) -> CloseFrame<'static> {
        CloseFrame::new(code, reason)
    }

    #[test]
    fn a_fatal_close_names_its_cause() {
        let intents = "Discord refused the bot's intents (close code 4014). On the Bot page of \
            the Discord Developer Portal, under \"Privileged Gateway Intents\", turn on the \
            Message Content intent.";
        let cases = [
            (
                Some(frame(4004, "Authentication failed.")),
                "Discord refused the bot token (close code 4004), check the Discord token",
            ),
            (
                Some(frame(4013, "Invalid intent(s).")),
                "Hybridge sent Discord intents that are not valid (close code 4013). This is a \
                bug in Hybridge.",
            ),
            (Some(frame(4014, "Disallowed intent(s).")), intents),
            (
                Some(frame(4010, "Invalid shard.")),
                "the Discord gateway closed for good with close code 4010: Invalid shard.",
            ),
            (None, "the Discord gateway closed for good"),
        ];
        for (frame, expected) in cases {
            assert_eq!(fatal_close(frame.as_ref()), expected, "{frame:?}");
        }
    }
}
