use serde_json::Value;

// The two tables that a total needs. The API adapter gives them to the engine, because the core
// uses nothing of them.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(not(test), expect(dead_code, reason = "no command reads them yet"))]
pub enum NetworthTable {
    Prices,
    Items,
}

// What the engine needs of a player, as Hypixel's answers hold it.
#[derive(Debug, Clone, PartialEq)]
pub struct NetworthQuestion {
    pub member: Value,
    pub museum: Option<Value>,
    pub bank: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NetworthFailure {
    // An item is no NBT data, or unpacks to too much.
    Undecodable,
    Other,
}
