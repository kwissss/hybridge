use super::Definition;
use super::boop::{Greeting, greet, greeting};

// The Halloween version of `/boop`.
pub const BOO: Definition = greeting(
    "boo",
    "Boo",
    "Make the bridge account boo a player, in the Halloween season",
    |core, invocation, now| greet(core, &BOO_GREETING, invocation, now),
);

static BOO_GREETING: Greeting = Greeting {
    definition: &BOO,
    out_of_season: Some("You can only do this during Halloween!"),
};
