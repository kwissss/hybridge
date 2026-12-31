use std::fmt;

// A player's UUID as 32 lowercase hex digits without dashes, the form of head emoji names and
// the store. Only parse makes one, so a name never becomes one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerUuid([u8; 32]);

impl PlayerUuid {
    pub const fn parse(text: &str) -> Option<Self> {
        let Some(digits) = text.as_bytes().as_array::<32>() else {
            return None;
        };
        let mut index = 0;
        while index < digits.len() {
            if !matches!(digits[index], b'0'..=b'9' | b'a'..=b'f') {
                return None;
            }
            index += 1;
        }
        Some(Self(*digits))
    }

    pub fn as_str(&self) -> &str {
        str::from_utf8(&self.0).expect("hex digits are ASCII")
    }

    // In the groups of 8, 4, 4, 4, and 12 digits.
    pub fn with_dashes(&self) -> String {
        let digits = self.as_str();
        [0..8, 8..12, 12..16, 16..20, 20..32]
            .map(|group| &digits[group])
            .join("-")
    }
}

impl fmt::Display for PlayerUuid {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for PlayerUuid {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}
