use crate::bridge::stop_reason;

// azalea reconnects with the login that it holds, and it only logs that this login no longer works.
// So the bridge sees that only from tries that end before the game. An outage of Hypixel looks the
// same, and a new login from the stored token does no harm then.
const TRIES: u32 = 3;

// Takes the disconnects in a row that came before the game let the account in, whether this try
// got in, and the reason of its disconnect. Returns the new count, and whether the bridge logs in
// again.
pub(crate) fn after_disconnect(tries: u32, reached_game: bool, reason: &str) -> (u32, bool) {
    let tries = if reached_game { 0 } else { tries + 1 };
    let log_in = stop_reason(reason).is_none()
        && (tries >= TRIES
            || reason
                .to_ascii_lowercase()
                .contains("failed to verify username"));
    (tries, log_in)
}

#[cfg(test)]
mod tests {
    use super::after_disconnect;

    // The disconnects of one session in order: whether the try reached the game, and the reason.
    fn logs_in_again(disconnects: &[(bool, &str)]) -> Vec<bool> {
        let mut tries = 0;
        disconnects
            .iter()
            .map(|&(reached_game, reason)| {
                let (count, log_in) = after_disconnect(tries, reached_game, reason);
                tries = count;
                log_in
            })
            .collect()
    }

    #[test]
    fn the_third_try_in_a_row_that_does_not_reach_the_game_starts_a_login() {
        assert_eq!(
            logs_in_again(&[(false, ""), (false, "Timed out"), (false, "")]),
            [false, false, true]
        );
    }

    #[test]
    fn a_try_that_reaches_the_game_starts_the_count_again() {
        assert_eq!(
            logs_in_again(&[
                (false, ""),
                (false, ""),
                (true, ""),
                (false, ""),
                (false, ""),
                (false, ""),
            ]),
            [false, false, false, false, false, true]
        );
    }

    // A new login cannot end a ban, and after a login from another place it would push that one out.
    #[test]
    fn a_stop_reason_starts_no_login() {
        let banned = "You are temporarily banned for 29d from this server!";
        assert_eq!(
            logs_in_again(&[(false, ""), (false, ""), (false, banned)]),
            [false, false, false]
        );
        assert_eq!(
            logs_in_again(&[(false, ""), (false, ""), (false, "Server closed")]),
            [false, false, true]
        );
    }

    #[test]
    fn a_refused_username_starts_a_login_at_once() {
        assert_eq!(
            logs_in_again(&[(false, "Failed to verify username!")]),
            [true]
        );
    }
}
