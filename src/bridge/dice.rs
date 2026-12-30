use std::collections::HashMap;

use super::{Action, Core, Part, PlayerUuid, RowChanges};

// One roll can be a large profit or a loss, so a place on the board needs more of them.
pub(super) const ROLLS_FOR_A_PLACE: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dice {
    Normal,
    High,
}

// SkyBlock tries the 7 first, then the 6, and then the others with equal chances. The numbers are
// from https://hypixelskyblock.minecraft.wiki/w/Archfiend_Dice and
// https://hypixelskyblock.minecraft.wiki/w/High_Class_Archfiend_Dice, read on 2026-12-25.
pub(super) struct Rules {
    pub name: &'static str,
    // The 7 and the 6 each come once in this many tries.
    pub seven: u32,
    pub six: u32,
    // In coins. A 7 pays none, because its Archfiend Dye counts as a trophy of its own.
    pub cost: i64,
    pub prize: i64,
    // What a 1 to a 5 does.
    pub health: [i32; 5],
}

const ARCHFIEND: Rules = Rules {
    name: "Archfiend Dice",
    seven: 6_666,
    six: 24,
    cost: 666_666,
    prize: 15_000_000,
    health: [-120, -80, -40, 40, 80],
};

const HIGH_CLASS: Rules = Rules {
    name: "High Class Archfiend Dice",
    seven: 666,
    six: 16,
    cost: 6_666_666,
    prize: 100_000_000,
    health: [-300, -200, -100, 100, 200],
};

impl Dice {
    pub const ALL: [Dice; 2] = [Dice::Normal, Dice::High];

    // The word for the command and in the database.
    pub fn name(self) -> &'static str {
        match self {
            Dice::Normal => "normal",
            Dice::High => "high",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        (Self::ALL.into_iter()).find(|dice| dice.name().eq_ignore_ascii_case(name))
    }

    pub(super) fn rules(self) -> &'static Rules {
        match self {
            Dice::Normal => &ARCHFIEND,
            Dice::High => &HIGH_CLASS,
        }
    }
}

// The rolls of one player on one of the dice.
#[derive(Debug, Clone, PartialEq)]
pub struct DiceCount {
    pub uuid: PlayerUuid,
    pub dice: Dice,
    pub rolls: u32,
    pub sixes: u32,
    pub sevens: u32,
    // The dry streak that runs now, and the longest one, which can be the same.
    pub dry: u32,
    pub longest_dry: u32,
    // The win streak that runs now, and the longest one, which can be the same. A roll of 1 to 5
    // ends it, and a roll on the other dice does not.
    pub win_streak: u32,
    pub longest_win_streak: u32,
}

impl DiceCount {
    fn add(&mut self, side: u32) {
        self.rolls += 1;
        match side {
            6 => self.sixes += 1,
            7 => self.sevens += 1,
            _ => {
                self.dry += 1;
                self.longest_dry = self.longest_dry.max(self.dry);
                self.win_streak = 0;
                return;
            }
        }
        self.dry = 0;
        self.win_streak += 1;
        self.longest_win_streak = self.longest_win_streak.max(self.win_streak);
    }

    pub(super) fn profit(&self) -> i64 {
        let rules = self.dice.rules();
        i64::from(self.sixes) * rules.prize - i64::from(self.rolls) * rules.cost
    }

    // The sixes that chance predicts for the rolls, rounded: rolls × (1 − 1/seven) × 1/six.
    pub(super) fn expected_sixes_in_tenths(&self) -> u64 {
        let rules = self.dice.rules();
        let (seven, six) = (u64::from(rules.seven), u64::from(rules.six));
        let tries = seven * six;
        (u64::from(self.rolls) * (seven - 1) * 10 + tries / 2) / tries
    }
}

// The counts of one player or of everyone, on both dice together.
#[derive(Default)]
pub(super) struct Totals {
    pub rolls: u64,
    pub sixes: u64,
    pub sevens: u64,
    pub profit: i64,
}

impl Totals {
    pub fn of<'a>(counts: impl IntoIterator<Item = &'a DiceCount>) -> Self {
        let mut totals = Self::default();
        for count in counts {
            totals.rolls += u64::from(count.rolls);
            totals.sixes += u64::from(count.sixes);
            totals.sevens += u64::from(count.sevens);
            totals.profit += count.profit();
        }
        totals
    }
}

pub(super) struct Placed {
    pub uuid: PlayerUuid,
    pub profit: i64,
    // Equal profits share a place, and the next one counts them all.
    pub place: usize,
}

#[derive(Default)]
pub(super) struct DiceStats {
    // One count for each of the dice that the player rolled.
    counts: HashMap<PlayerUuid, Vec<DiceCount>>,
}

impl DiceStats {
    pub fn new(rows: Vec<DiceCount>) -> Self {
        let mut stats = Self::default();
        for row in rows {
            stats.counts.entry(row.uuid).or_default().push(row);
        }
        stats
    }

    pub fn uuids(&self) -> impl Iterator<Item = PlayerUuid> {
        self.counts.keys().copied()
    }

    pub fn of(&self, uuid: PlayerUuid) -> &[DiceCount] {
        self.counts.get(&uuid).map_or(&[], Vec::as_slice)
    }

    pub fn everyone(&self) -> Totals {
        Totals::of(self.counts.values().flatten())
    }

    fn count_mut(&mut self, uuid: PlayerUuid, dice: Dice) -> &mut DiceCount {
        let counts = self.counts.entry(uuid).or_default();
        let at = (counts.iter().position(|count| count.dice == dice)).unwrap_or_else(|| {
            counts.push(DiceCount {
                uuid,
                dice,
                rolls: 0,
                sixes: 0,
                sevens: 0,
                dry: 0,
                longest_dry: 0,
                win_streak: 0,
                longest_win_streak: 0,
            });
            counts.len() - 1
        });
        &mut counts[at]
    }
}

// What a roll changed, with the counts after it.
pub(super) struct Counted {
    // The dry streak before the roll.
    pub dry: u32,
    pub on_this_dice: DiceCount,
    pub on_both: Totals,
    pub takes_the_lead: bool,
    pub save: Action,
}

impl Core {
    pub(super) fn count_roll(&mut self, uuid: PlayerUuid, dice: Dice, side: u32) -> Counted {
        let led = self.leads_dice_alone(uuid);
        let count = self.dice_stats.count_mut(uuid, dice);
        let dry = count.dry;
        count.add(side);
        let on_this_dice = count.clone();
        let save = Action::Save(Part::DiceStats(RowChanges {
            written: vec![on_this_dice.clone()],
            removed: vec![],
        }));
        Counted {
            dry,
            on_this_dice,
            on_both: Totals::of(self.dice_stats.of(uuid)),
            // A tenth roll can take the lead with a loss, above larger losses.
            takes_the_lead: side == 6 && !led && self.leads_dice_alone(uuid),
            save,
        }
    }

    fn leads_dice_alone(&self, uuid: PlayerUuid) -> bool {
        match self.dice_board().as_slice() {
            [first] => first.uuid == uuid,
            [first, second, ..] => first.uuid == uuid && second.place > 1,
            [] => false,
        }
    }

    // The players with a place, in the guild or not, from the highest profit to the lowest, and by
    // name in a place.
    pub(super) fn dice_board(&self) -> Vec<Placed> {
        let mut profits: Vec<(i64, PlayerUuid)> = (self.dice_stats.counts.iter())
            .map(|(uuid, counts)| (Totals::of(counts), *uuid))
            .filter(|(totals, _)| totals.rolls >= u64::from(ROLLS_FOR_A_PLACE))
            .map(|(totals, uuid)| (totals.profit, uuid))
            .collect();
        profits.sort_by_cached_key(|(profit, uuid)| {
            (std::cmp::Reverse(*profit), self.shown_name(uuid).sort_key())
        });
        let mut board: Vec<Placed> = Vec::new();
        for (index, (profit, uuid)) in profits.into_iter().enumerate() {
            let place = match board.last() {
                Some(above) if above.profit == profit => above.place,
                _ => index + 1,
            };
            board.push(Placed {
                uuid,
                profit,
                place,
            });
        }
        board
    }
}
