use super::PlayerUuid;

// Discord's docs do not say whether two emojis of an app may share a name, so a new face goes up
// under the other of two names before the old emoji goes. The second name spells the UUID's
// digits 0 to f as the letters g to v, which no UUID holds, at the same 32 characters.
pub(super) fn emoji_name(uuid: PlayerUuid, second: bool) -> String {
    let digits = uuid.as_str().chars();
    if !second {
        return digits.collect();
    }
    let letter = |digit: char| char::from_digit(digit.to_digit(16).unwrap_or(0) + 16, 32);
    digits.filter_map(letter).collect()
}

pub(super) fn head_of(name: &str) -> Option<(PlayerUuid, bool)> {
    if let Some(uuid) = PlayerUuid::parse(name) {
        return Some((uuid, false));
    }
    let digit = |letter: char| {
        let value = letter.to_digit(32).filter(|value| *value >= 16)?;
        char::from_digit(value - 16, 16).filter(|_| letter.is_ascii_lowercase())
    };
    let digits: Option<String> = name.chars().map(digit).collect();
    Some((PlayerUuid::parse(&digits?)?, true))
}
