use serde_json::Value;

use super::discord_text::OutsideText;

const FISHING_FESTIVAL: &str = "Fishing Festival";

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

    // The perk decides and not the mayor's name, because Marina runs without it too, and a
    // minister can bring it.
    pub(super) fn has_fishing_festival(&self) -> bool {
        (self.mayor.perks.iter())
            .chain(self.minister.iter().flat_map(|minister| &minister.perks))
            .any(|perk| perk.name.plain() == FISHING_FESTIVAL)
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
    })
}

// Hypixel's text has color codes, each a section sign and one character.
fn without_colors(text: &str) -> String {
    let mut parts = text.split('§');
    let first = parts.next().unwrap_or_default();
    let rest = parts.flat_map(|part| part.chars().skip(1));
    let plain: String = first.chars().chain(rest).collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}
