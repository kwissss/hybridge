use serde_json::Value;

use super::discord_text::OutsideText;

const FISHING_FESTIVAL: &str = "Fishing Festival";
const MOLTEN_FORGE: &str = "Molten Forge";
// Jerry's perk brings the perks of another mayor for 6 hours each, and Hypixel does not name them.
const PERKPOCALYPSE: &str = "Perkpocalypse";

// The answer of Hypixel's election endpoint.
pub(super) struct Election {
    // The SkyBlock year of the election that the mayor won.
    pub(super) year: u64,
    pub(super) mayor: Politician,
    // A special mayor, such as Jerry, has no minister with a perk.
    pub(super) minister: Option<Politician>,
    // None also for a vote without candidates. Hypixel leaves it out while no voting is open.
    pub(super) open: Option<OpenElection>,
}

pub(super) struct OpenElection {
    pub(super) year: u64,
    pub(super) candidates: Vec<Politician>,
}

pub(super) struct Politician {
    pub(super) name: OutsideText,
    pub(super) perks: Vec<Perk>,
    // Only a candidate has votes, and 0 when Hypixel gives none.
    pub(super) votes: u64,
}

pub(super) struct Perk {
    pub(super) name: OutsideText,
    pub(super) description: OutsideText,
    // Whether this is the one perk that its candidate brings as the minister. Hypixel picks it at
    // random, and no perk of a special candidate has it.
    pub(super) as_minister: bool,
}

impl Election {
    // None for an answer without a readable mayor, or with an unreadable open election, which
    // counts as a failed read.
    pub(super) fn read(json: &Value) -> Option<Self> {
        let mayor = &json["mayor"];
        let minister = &mayor["minister"];
        let open = match json.get("current") {
            Some(current) => Some(OpenElection {
                year: current["year"].as_u64()?,
                candidates: (current["candidates"].as_array()?.iter())
                    .filter_map(politician)
                    .collect(),
            }),
            None => None,
        }
        .filter(|open| !open.candidates.is_empty());
        Some(Self {
            year: mayor["election"]["year"].as_u64()?,
            mayor: politician(mayor)?,
            minister: minister["name"]
                .as_str()
                .zip(perk(&minister["perk"]))
                .map(|(name, perk)| Politician {
                    name: name.into(),
                    perks: vec![perk],
                    votes: 0,
                }),
            open,
        })
    }

    pub(super) fn has_fishing_festival(&self) -> bool {
        self.has(FISHING_FESTIVAL)
    }

    // Whether the Forge is faster in the whole term. None when it can change within the term.
    pub(super) fn has_molten_forge(&self) -> Option<bool> {
        (!self.has(PERKPOCALYPSE)).then(|| self.has(MOLTEN_FORGE))
    }

    // The perk decides and not the mayor's name, because Marina runs without her festival too, and a
    // minister can bring a perk.
    fn has(&self, name: &str) -> bool {
        (self.mayor.perks.iter())
            .chain(self.minister.iter().flat_map(|minister| &minister.perks))
            .any(|perk| perk.name.plain() == name)
    }
}

fn politician(json: &Value) -> Option<Politician> {
    Some(Politician {
        name: json["name"].as_str()?.into(),
        perks: json["perks"].as_array()?.iter().filter_map(perk).collect(),
        votes: json["votes"].as_u64().unwrap_or(0),
    })
}

fn perk(json: &Value) -> Option<Perk> {
    Some(Perk {
        name: json["name"].as_str()?.into(),
        description: without_colors(json["description"].as_str()?).into(),
        as_minister: json["minister"] == true,
    })
}

// Hypixel's text has color codes, each a section sign and one character.
pub(super) fn without_colors(text: &str) -> String {
    let mut parts = text.split('§');
    let first = parts.next().unwrap_or_default();
    let rest = parts.flat_map(|part| part.chars().skip(1));
    let plain: String = first.chars().chain(rest).collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}
