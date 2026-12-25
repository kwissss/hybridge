// The names of SkyBlock items. Hypixel's list has most of them. An enchantment, a pet, a rune, a
// shard, a dye, and most skins are only an ID there or in a price table, and get their names from
// its words.

// The longest name of an item in the recorded tables has 54 characters.
const MAX_NAME: usize = 80;

const SMALL_WORDS: [&str; 9] = ["a", "and", "at", "for", "in", "o", "of", "on", "the"];

const RARITIES: [&str; 8] = [
    "COMMON",
    "UNCOMMON",
    "RARE",
    "EPIC",
    "LEGENDARY",
    "MYTHIC",
    "SPECIAL",
    "VERY_SPECIAL",
];

// The pets of two words, so that PET_SKIN_BLACK_CAT_LOAF names a skin of the Black Cat.
const LONG_PETS: [&str; 16] = [
    "BABY_YETI",
    "BLACK_CAT",
    "BLUE_WHALE",
    "ENDER_DRAGON",
    "FLYING_FISH",
    "GLACITE_GOLEM",
    "GOLDEN_DRAGON",
    "HERMIT_CRAB",
    "JADE_DRAGON",
    "MAGMA_CUBE",
    "MITHRIL_GOLEM",
    "MOOSHROOM_COW",
    "ORCHID_MANTIS",
    "ROSE_DRAGON",
    "SKELETON_HORSE",
    "WITHER_SKELETON",
];

// The IDs whose words are not the name that the game shows.
const ENCHANTMENTS: &[(&str, &str)] = &[
    ("AIMING", "Dragon Tracer"),
    ("ARCANE", "Woodsplitter"),
    ("DRAGON_HUNTER", "Gravity"),
    ("FEROCIOUS_MANA", "Vivacious Vitality"),
    ("HARDENED_MANA", "Hardened Vitality"),
    ("LOOTING_NEW", "Looting"),
    ("MAGMARIZER", "Pyroclasm"),
    ("MANA_VAMPIRE", "Vampiric Vitality"),
    ("PRISTINE", "Prismatic"),
    ("STRONG_MANA", "Strong Vitality"),
    ("SYPHON", "Drain"),
    ("TRIPLE_STRIKE", "Triple-Strike"),
    ("TURBO_CACTUS", "Turbo Cacti"),
    ("TURBO_COCO", "Turbo Cocoa"),
    ("ULTIMATE_BOBBIN_TIME", "Bobbin' Time"),
    ("ULTIMATE_JERRY", "Ultimate Jerry"),
    ("ULTIMATE_REITERATE", "Duplex"),
    ("ULTIMATE_WISE", "Ultimate Wise"),
];

const SHARDS: &[(&str, &str)] = &[
    ("ABYSSAL_LANTERN", "Abyssal Lanternfish"),
    ("BRUISER", "Zealot Bruiser"),
    ("BURNINGSOUL", "Inferno Demonlord"),
    ("CINDER_BAT", "Cinderbat"),
    ("CROPEETLE", "Beetle"),
    ("ENDSTONE_PROTECTOR", "End Stone Protector"),
    ("FLIP_FLOPPER", "Flipflopper"),
    ("LOTUS_FISH", "Lotusfish"),
    ("NIGHT_SQUID", "Inkling"),
    ("PACKRAT_SKULL", "Packrat"),
    ("PEST", "Field Mouse"),
    ("SEA_ARCHER", "Bogged"),
    ("SEA_EMPEROR", "Loch Emperor"),
    ("SEA_SHINE", "Seashine"),
    ("STRIDER_SURFER", "Stridersurfer"),
    ("TERMITE", "Earthworm"),
    ("WITHER_SPECTER", "Wither Spectre"),
    ("XYZ", "XYZ"),
];

const RUNES: &[(&str, &str)] = &[
    ("AXE_FADING_BLUE", "Fading Blue"),
    ("AXE_FADING_GREEN", "Fading Green"),
    ("AXE_FADING_WHITE", "Fading White"),
    ("BLOOD_2", "Blood"),
    ("DRAGON", "End"),
    ("MAGIC", "Magical"),
    ("ZOMBIE_SLAYER", "Pestilence"),
];

const PETS: &[(&str, &str)] = &[
    ("CAT", "Black Cat"),
    ("GOLEM", "Iron Golem"),
    ("MOOSHROOM", "Mooshroom Cow"),
    ("PHEONIX", "Phoenix"),
    ("TYRANNOSAURUS", "T-Rex"),
    ("WHALE", "Blue Whale"),
];

const PET_SKINS: &[(&str, &str)] = &[
    ("CANDY_SLIME_SPIRIT", "Candy Slime Spirit Skin"),
    ("ELEMENTAL_AIR_SPIRIT", "Elemental Air Spirit Skin"),
    ("ELEMENTAL_EARTH_SPIRIT", "Elemental Earth Spirit Skin"),
    ("ELEMENTAL_FIRE_SPIRIT", "Elemental Fire Spirit Skin"),
    ("ELEMENTAL_WATER_SPIRIT", "Elemental Water Spirit Skin"),
    (
        "ENDER_DRAGON_SWAP_PLUSHIE",
        "Super Plushie Ender Dragon Skin",
    ),
    ("FAIRY_SLIME_SPIRIT", "Fairy Slime Spirit Skin"),
    ("FOUR_SEASONS_GRIFFIN", "Four Seasons Griffin Skin"),
    (
        "GOLDEN_DRAGON_SWAP_PLUSHIE",
        "Super Plushie Golden Dragon Skin",
    ),
    ("GRANDMA_WOLF_REAL", "Real Grandma Wolf Skin"),
    ("LION_LIONESS_NEW", "Lioness Lion Skin"),
    ("SNOWBALL_SPIRIT", "Snowball Spirit Skin"),
    ("SNOW_OWL", "Snow Owl Skin"),
];

const OTHERS: &[(&str, &str)] = &[
    ("ANVIL:2", "Damaged Anvil"),
    ("BACKPACK_CAT_O_LANTERN", "Cat-o-Lantern Skin"),
    ("COAL:1", "Charcoal"),
    ("DEAD_MANS_CHESTPLATE", "Dead Man's Chestplate"),
    ("DOUBLE_GUMBALL_FLUX", "Gumball Machine Power Orb Skin"),
    ("DOUBLE_ICE_CREAM_FLUX", "Ice Cream Cone Power Orb Skin"),
    ("DOUBLE_PHONE_BOOTH_FLUX", "Phone Booth Power Orb Skin"),
    ("DUMPSTER_DIVER", "Dumpster Diver Helmet Skin"),
    ("DYE_COPPER", "Brass Dye"),
    ("END_BARN_SKIN", "The End Barn Skin"),
    ("FERMENTO_ULTIMATE", "Harvester Helmet Skin"),
    ("INFERNO_FUEL_BLAZE_ROD", "Inferno Minion Fuel"),
    ("INFERNO_FUEL_CRUDE_GABAGOOL", "Inferno Minion Fuel"),
    ("INFERNO_FUEL_NETHER_STALK", "Inferno Minion Fuel"),
    ("INFERNO_HEAVY_CRUDE_GABAGOOL", "Inferno Minion Fuel"),
    ("INFERNO_HYPERGOLIC_CRUDE_GABAGOOL", "Inferno Minion Fuel"),
    ("INK_SACK:15", "Bone Meal"),
    ("NECRON_CELESTIAL", "Celestial Necron's Helmet Skin"),
    ("POLAR_NIGHTS_POWER_FLUX", "Polar Nights Power Orb Skin"),
    ("QUARTZ_BLOCK:1", "Chiseled Quartz Block"),
    ("REKINDLED_EMBER_BURNING", "Smoldering Ember Skin"),
    ("SNOW_UNION", "Snow Union I"),
    ("SPOOKY_TREE", "Great Spook Tree"),
    ("STORM_CELESTIAL", "Celestial Storm's Helmet Skin"),
    ("SUNS_GRASP", "Sun's Grasp"),
];

// A name from Hypixel's list without its color codes and its placeholders, or None when nothing
// readable is left. The colon and the bar would give an answer in the game the look of another
// one.
pub(super) fn clean(name: &str) -> Option<String> {
    let mut text = String::new();
    let mut characters = name.chars();
    while let Some(character) = characters.next() {
        match character {
            '§' => {
                characters.next();
            }
            ':' | '|' | '·' => {}
            character if character.is_control() => {}
            character => text.push(character),
        }
    }
    // Between two `%%` stands a color, as in "%%red%%Volcanic Rock".
    let words: String = text.split("%%").step_by(2).collect();
    readable(words.split_whitespace().collect::<Vec<_>>().join(" "))
}

// The name that the words of an ID give.
pub(super) fn from_id(id: &str) -> Option<String> {
    readable(named(id))
}

fn readable(name: String) -> Option<String> {
    let has_letter = name.chars().any(char::is_alphanumeric);
    (has_letter && name.chars().count() <= MAX_NAME).then_some(name)
}

fn named(id: &str) -> String {
    if let Some(name) = in_table(OTHERS, id) {
        return name.into();
    }
    if let Some(rest) = id.strip_prefix("ENCHANTMENT_") {
        return enchantment(rest);
    }
    if let Some(shard) = id.strip_prefix("SHARD_") {
        return format!("{} Shard", table_or_words(SHARDS, shard));
    }
    if let Some(essence) = id.strip_prefix("ESSENCE_") {
        return format!("{} Essence", title(essence));
    }
    if let Some(dye) = id.strip_prefix("DYE_") {
        return format!("{} Dye", title(dye));
    }
    if let Some(rune) = id.strip_prefix("RUNE-") {
        let (rune, level) = rune.rsplit_once('-').unwrap_or((rune, ""));
        return joined(&[&table_or_words(RUNES, rune), "Rune", &title(level)]);
    }
    if let Some(pet) = id.strip_prefix("PET-") {
        return self::pet(pet);
    }
    if let Some(skin) = id.strip_prefix("PET_SKIN_") {
        return pet_skin(skin);
    }
    if let Some(potion) = id.strip_prefix("POTION-") {
        let (potion, level) = potion.split_once('-').unwrap_or((potion, ""));
        return joined(&[&title(potion), "Potion", &title(level)]);
    }
    if let Some(orb) = id.strip_suffix("_FLUX") {
        return format!("{} Power Orb Skin", title(orb));
    }
    if id.ends_with("_BACKPACK") {
        return format!("{} Skin", title(id));
    }
    if let Some(item) = id.strip_suffix("-PERFECT") {
        let item = item.strip_prefix("STARRED_").unwrap_or(item);
        return format!("Perfect {}", title(item));
    }
    title(id)
}

fn enchantment(rest: &str) -> String {
    let (words, level) = match rest.rsplit_once('_') {
        Some((words, level)) if level.bytes().all(|byte| byte.is_ascii_digit()) => (words, level),
        _ => (rest, ""),
    };
    let name = in_table(ENCHANTMENTS, words).map_or_else(
        || title(words.strip_prefix("ULTIMATE_").unwrap_or(words)),
        String::from,
    );
    joined(&[&name, level])
}

// BLACK_CAT-LEGENDARY, with -100 for a pet of level 100.
fn pet(rest: &str) -> String {
    let mut parts = rest.split('-');
    let pet = parts.next().unwrap_or_default();
    let rarity = parts.next().unwrap_or_default();
    let level = parts.next().map(|level| format!("Level {}", title(level)));
    if !RARITIES.contains(&rarity) {
        return format!("{} Pet", title(rest));
    }
    let level = level.unwrap_or_default();
    joined(&[&title(rarity), &table_or_words(PETS, pet), "Pet", &level])
}

fn pet_skin(rest: &str) -> String {
    if let Some(name) = in_table(PET_SKINS, rest) {
        return name.into();
    }
    let long = LONG_PETS.iter().find_map(|pet| {
        let skin = rest.strip_prefix(pet)?.strip_prefix('_')?;
        Some((*pet, skin))
    });
    match long.or_else(|| rest.split_once('_')) {
        // The Azure Sea Slug is a skin of the Slug.
        Some((pet, skin)) if skin.ends_with(&format!("_{pet}")) => format!("{} Skin", title(skin)),
        Some((pet, skin)) => format!("{} {} Skin", title(skin), table_or_words(PETS, pet)),
        None => format!("{} Skin", title(rest)),
    }
}

fn in_table(table: &[(&str, &'static str)], id: &str) -> Option<&'static str> {
    (table.iter())
        .find(|(known, _)| *known == id)
        .map(|(_, name)| *name)
}

fn table_or_words(table: &[(&str, &'static str)], id: &str) -> String {
    in_table(table, id).map_or_else(|| title(id), String::from)
}

fn joined(parts: &[&str]) -> String {
    let parts: Vec<&str> = (parts.iter().copied())
        .filter(|part| !part.is_empty())
        .collect();
    parts.join(" ")
}

// Only letters and digits of an ID go into a name, because the ID can come from a service that is
// not Hypixel's.
fn title(id: &str) -> String {
    let words = id
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .enumerate()
        .map(|(at, word)| {
            if word == "XP" {
                return word.into();
            }
            let word = word.to_ascii_lowercase();
            if at > 0 && SMALL_WORDS.contains(&word.as_str()) {
                return word;
            }
            let (first, rest) = word.split_at(1);
            first.to_ascii_uppercase() + rest
        });
    words.collect::<Vec<_>>().join(" ")
}
