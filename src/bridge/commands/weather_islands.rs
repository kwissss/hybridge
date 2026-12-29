// The islands with weather, from https://hypixelskyblock.minecraft.wiki/w/Weather.
use crate::bridge::item_search::{Match, Words, best};

pub(super) struct Island {
    pub(super) name: &'static str,
    pub(super) mild: Effects,
    pub(super) extreme: Effects,
}

pub(super) struct Effects {
    // The name of the weather on this island.
    pub(super) weather: &'static str,
    pub(super) bonuses: &'static str,
}

static ISLANDS: [Island; 11] = [
    Island {
        name: "Spider's Den",
        mild: Effects {
            weather: "Rain",
            bonuses: "Fishing Speed +25, Combat Wisdom +5, Sea Creature Chance +2.5, Rain Slimes can spawn",
        },
        extreme: Effects {
            weather: "Thunderstorm",
            bonuses: "Fishing Speed +50, Combat Wisdom +10, Sea Creature Chance +5, Rain Slimes and Toxic Rain Slimes can spawn",
        },
    },
    Island {
        name: "Backwater Bayou",
        mild: Effects {
            weather: "Smog",
            bonuses: "Fishing Speed +25, Treasure Chance +1, Sea Creature Chance +2.5",
        },
        extreme: Effects {
            weather: "Acid Rain",
            bonuses: "Fishing Speed +50, Treasure Chance +2.5, Sea Creature Chance +5, +20% chance to catch 2 pieces of Junk at once",
        },
    },
    Island {
        name: "Crimson Isle",
        mild: Effects {
            weather: "Ashfall",
            bonuses: "Fishing Speed +25, Trophy Chance +2.5, Combat Wisdom +5",
        },
        extreme: Effects {
            weather: "Hellstorm",
            bonuses: "Fishing Speed +50, Trophy Chance +5, Combat Wisdom +10, Trophy Fish are 5% more likely to be gold or diamond",
        },
    },
    Island {
        name: "Moonglade Marsh",
        mild: Effects {
            weather: "Moonfall",
            bonuses: "Fishing Speed +25, Foraging Fortune +10, Sea Creature Chance +2.5",
        },
        extreme: Effects {
            weather: "Thunderstorm",
            bonuses: "Fishing Speed +50, Foraging Fortune +25, Sea Creature Chance +5, Forest Whispers +10%",
        },
    },
    Island {
        name: "Lotus Atoll",
        mild: Effects {
            weather: "Tropical Rain",
            bonuses: "Fishing Speed +25, Trophy Chance +2.5, Sea Creature Chance +2.5, Wetlands Frogs can be fished up",
        },
        extreme: Effects {
            weather: "Blossoming",
            bonuses: "Fishing Speed +50, Trophy Chance +5, Sea Creature Chance +5, Trophy Frogs are 5% more likely to be gold or diamond",
        },
    },
    Island {
        name: "The Garden",
        mild: Effects {
            weather: "Rain",
            bonuses: "Farming Fortune +25, Bonus Pest Chance +5, Overbloom +2.5",
        },
        extreme: Effects {
            weather: "Blooming",
            bonuses: "Farming Fortune +50, Bonus Pest Chance +10, Overbloom +5, Sowdust +10%",
        },
    },
    Island {
        name: "Dwarven Mines",
        mild: Effects {
            weather: "Breeze",
            bonuses: "Mining Speed +100, Mining Fortune +25, Fishing Speed +25",
        },
        extreme: Effects {
            weather: "Mist",
            bonuses: "Mining Speed +250, Mining Fortune +50, Fishing Speed +50, Mithril Powder +10%",
        },
    },
    Island {
        name: "Crystal Hollows",
        mild: Effects {
            weather: "Breeze",
            bonuses: "Mining Speed +100, Mining Fortune +25, Fishing Speed +25",
        },
        extreme: Effects {
            weather: "Rockfall",
            bonuses: "Mining Speed +250, Mining Fortune +50, Fishing Speed +50, Gemstone Powder +10%",
        },
    },
    Island {
        name: "Glacite Tunnels",
        mild: Effects {
            weather: "Breeze",
            bonuses: "Mining Speed +100, Mining Fortune +25, Fishing Speed +25",
        },
        extreme: Effects {
            weather: "Snowstorm",
            bonuses: "Mining Speed +250, Mining Fortune +50, Fishing Speed +50, Glacite Powder +10%",
        },
    },
    Island {
        name: "The End",
        mild: Effects {
            weather: "Wispfall",
            bonuses: "Mining Fortune +25, Combat Wisdom +5, Tracking +1",
        },
        extreme: Effects {
            weather: "Voidstorm",
            bonuses: "Mining Fortune +50, Combat Wisdom +10, Tracking +2.5, Superior Dragon chance +1%",
        },
    },
    Island {
        name: "Jerry's Workshop",
        mild: Effects {
            weather: "Breeze",
            bonuses: "Fishing Speed +25, Sea Creature Chance +5, Treasure Chance +2.5",
        },
        extreme: Effects {
            weather: "Blizzard",
            bonuses: "Fishing Speed +50, Sea Creature Chance +10, Treasure Chance +5, Ice Essence +10%",
        },
    },
];

pub(super) fn find(typed: &str) -> Option<&'static Island> {
    let typed = Words::of(typed);
    let names = ISLANDS.each_ref().map(|island| Words::of(island.name));
    [Match::Exact, Match::Words, Match::Typo]
        .into_iter()
        .find_map(|how| best(&typed, names.iter(), how))
        .map(|at| &ISLANDS[at])
}
