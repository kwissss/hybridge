// A short hash of the image of an emoji that the bridge uploads: the first 8 bytes of its
// SHA-256, in hex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Art(String);

impl Art {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for Art {
    fn from(art: String) -> Self {
        Self(art)
    }
}

impl From<&str> for Art {
    fn from(art: &str) -> Self {
        Self(art.into())
    }
}
