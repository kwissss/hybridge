use std::fmt;

// The ID of a SkyBlock profile, which its members share. Hypixel writes it with dashes, and takes it
// without them too.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProfileId([u8; 16]);

impl ProfileId {
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.replace('-', "");
        let valid = digits.len() == 32 && digits.bytes().all(|digit| digit.is_ascii_hexdigit());
        valid.then(|| {
            u128::from_str_radix(&digits, 16)
                .map(|id| Self(id.to_be_bytes()))
                .expect("32 hex digits")
        })
    }
}

impl fmt::Display for ProfileId {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:032x}", u128::from_be_bytes(self.0))
    }
}

impl fmt::Debug for ProfileId {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
