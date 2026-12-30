// The XP that each level of a pet costs. A test compares these numbers with the ones of
// assets/skyhelper-networth/constants/pets.js.

// The first level costs nothing, so the first number is the cost of level 2 of a common pet.
pub(in crate::bridge) const LEVELS: [u64; 219] = [
    100, 110, 120, 130, 145, 160, 175, 190, 210, 230, 250, 275, 300, 330, 360, 400, 440, 490, 540,
    600, 660, 730, 800, 880, 960, 1050, 1150, 1260, 1380, 1510, 1650, 1800, 1960, 2130, 2310, 2500,
    2700, 2920, 3160, 3420, 3700, 4000, 4350, 4750, 5200, 5700, 6300, 7000, 7800, 8700, 9700,
    10_800, 12_000, 13_300, 14_700, 16_200, 17_800, 19_500, 21_300, 23_200, 25_200, 27_400, 29_800,
    32_400, 35_200, 38_200, 41_400, 44_800, 48_400, 52_200, 56_200, 60_400, 64_800, 69_400, 74_200,
    79_200, 84_700, 90_700, 97_200, 104_200, 111_700, 119_700, 128_200, 137_200, 146_700, 156_700,
    167_700, 179_700, 192_700, 206_700, 221_700, 237_700, 254_700, 272_700, 291_700, 311_700,
    333_700, 357_700, 383_700, 411_700, 441_700, 476_700, 516_700, 561_700, 611_700, 666_700,
    726_700, 791_700, 861_700, 936_700, 1_016_700, 1_101_700, 1_191_700, 1_286_700, 1_386_700,
    1_496_700, 1_616_700, 1_746_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
    1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
    1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
    1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
    1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
    1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
    1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
    1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
    1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
    1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
    1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
    1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
    1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700, 1_886_700,
];

// Where the costs of a rarity start in `LEVELS`.
pub(in crate::bridge) const RARITY_OFFSETS: [(&str, usize); 8] = [
    ("COMMON", 0),
    ("UNCOMMON", 6),
    ("RARE", 11),
    ("EPIC", 16),
    ("LEGENDARY", 20),
    ("MYTHIC", 20),
    ("SPECIAL", 20),
    ("VERY_SPECIAL", 20),
];

// The last level of the pets that go above level 100.
pub(in crate::bridge) const SPECIAL_LEVELS: [(&str, usize); 3] = [
    ("GOLDEN_DRAGON", 200),
    ("JADE_DRAGON", 200),
    ("ROSE_DRAGON", 200),
];

fn number_of(table: &[(&str, usize)], key: &str) -> Option<usize> {
    (table.iter())
        .find(|(known, _)| *known == key)
        .map(|(_, number)| *number)
}

// The place of a rarity among all of them. One that is not in the table is above Legendary.
pub(super) fn rarity(tier: &str) -> usize {
    (RARITY_OFFSETS.iter())
        .position(|(known, _)| *known == tier)
        .unwrap_or(RARITY_OFFSETS.len())
}

// The level, and the last level of the game. Above that one, each level costs what the last one did.
pub(super) fn pet_level(kind: &str, tier: &str, experience: u64) -> (u64, u64) {
    // Every rarity of the Bingo Pet levels as a common one.
    let tier = if kind == "BINGO" { "COMMON" } else { tier };
    // A rarity that is not in the table is above Legendary, and those share one offset.
    let offset = number_of(&RARITY_OFFSETS, tier).unwrap_or(20);
    let max_level = number_of(&SPECIAL_LEVELS, kind).unwrap_or(100);
    let costs = &LEVELS[offset..offset + max_level - 1];
    let mut level = 1;
    let mut rest = experience;
    for cost in costs {
        if rest < *cost {
            return (level, max_level as u64);
        }
        rest -= cost;
        level += 1;
    }
    (level + rest / costs[costs.len() - 1], max_level as u64)
}
