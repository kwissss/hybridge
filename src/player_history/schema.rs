// The schema of player-history.db, by the rules of docs/standards/database.md.
pub(super) const MIGRATIONS: &[&str] = &["
    PRAGMA application_id = 1213812808;
    CREATE TABLE player_reads (
        id INTEGER PRIMARY KEY,
        kind TEXT NOT NULL,         -- profile, player, museum, garden
        player TEXT,                -- NULL for a museum and a garden, which a co-op shares
        profile TEXT,               -- NULL for a player
        first_at INTEGER NOT NULL,
        last_at INTEGER NOT NULL,
        data BLOB NOT NULL
    ) STRICT;
    CREATE INDEX player_reads_of ON player_reads (kind, profile, player, last_at);
    CREATE INDEX player_reads_age ON player_reads (last_at);
    CREATE TABLE networths (
        player TEXT NOT NULL,
        profile TEXT NOT NULL,
        at INTEGER NOT NULL,
        total REAL NOT NULL,
        bank INTEGER NOT NULL,      -- 1 when the total counts the bank, 0 when not
        museum INTEGER NOT NULL,    -- the same for the museum
        PRIMARY KEY (player, profile, at)
    ) STRICT;
"];
