use std::cmp::Reverse;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::{Action, Core, Part, PlayerUuid, RowChanges, unix};

// What each player has before their first bet, daily, or pay for time online.
const START: u64 = 500;

// Time online pays once a minute, so a login or a logout moves the pay by less than a minute.
const PAY_EVERY: Duration = Duration::from_secs(60);
// The clock can jump while the host sleeps, and nobody saw who was online then.
const LONGEST_PAID: Duration = Duration::from_secs(120);
const HOUR_IN_MILLIS: u64 = 3_600_000;

// The bridge can miss a logout, so while it pays it reads the member list this often, and pays
// only members whom a list, a login, or a chat line showed online a short time ago. That is a few
// minutes longer, so a member who writes nothing keeps the pay while a failed read goes again.
const LIST_EVERY: Duration = Duration::from_secs(3_600);
const ONLINE_FOR: Duration = Duration::from_secs(65 * 60);

const DAY_IN_SECONDS: u64 = 86_400;
// A daily grows by this much with each day in a row, up to the most.
const STREAK_BONUS: u64 = 50;
const MOST_BONUS: u64 = 250;

// The play money of one player. Nobody can buy it, sell it, or trade it for coins.
#[derive(Debug, Clone, PartialEq)]
pub struct ChipAccount {
    pub uuid: PlayerUuid,
    pub balance: u64,
    // The parts of a chip that the time online has built up since the last whole chip. An hour has
    // as many parts as milliseconds, so a new rate keeps what the old one built up.
    pub online_parts: u32,
    // The UTC day of the last daily, counted from 1970, and how many days in a row had one.
    pub last_daily: Option<u32>,
    pub streak: u32,
}

impl ChipAccount {
    fn new(uuid: PlayerUuid) -> Self {
        Self {
            uuid,
            balance: START,
            online_parts: 0,
            last_daily: None,
            streak: 0,
        }
    }

    fn earn(&mut self, online: Duration, per_hour: u32) {
        let millis = u64::try_from(online.as_millis()).unwrap_or(u64::MAX);
        let parts = u64::from(self.online_parts) + millis.saturating_mul(per_hour.into());
        self.balance = self.balance.saturating_add(parts / HOUR_IN_MILLIS);
        self.online_parts = u32::try_from(parts % HOUR_IN_MILLIS).unwrap_or_default();
    }
}

#[derive(Default)]
pub(super) struct Chips {
    accounts: HashMap<PlayerUuid, ChipAccount>,
    // When the time online last paid, or None while it pays nothing.
    paid_at: Option<Instant>,
}

impl Chips {
    pub fn new(rows: Vec<ChipAccount>) -> Self {
        Self {
            accounts: rows.into_iter().map(|row| (row.uuid, row)).collect(),
            paid_at: None,
        }
    }

    pub fn uuids(&self) -> impl Iterator<Item = PlayerUuid> {
        self.accounts.keys().copied()
    }

    pub fn balance(&self, uuid: PlayerUuid) -> u64 {
        (self.accounts.get(&uuid)).map_or(START, |account| account.balance)
    }

    fn account_mut(&mut self, uuid: PlayerUuid) -> &mut ChipAccount {
        (self.accounts.entry(uuid)).or_insert_with(|| ChipAccount::new(uuid))
    }
}

pub(super) struct Daily {
    pub chips: u64,
    pub streak: u32,
    pub balance: u64,
    pub save: Action,
}

pub(super) struct ChipPlace {
    pub uuid: PlayerUuid,
    pub balance: u64,
    // Equal balances share a place, and the next one counts them all.
    pub place: usize,
}

fn saved(written: Vec<ChipAccount>) -> Action {
    Action::Save(Part::Chips(RowChanges {
        written,
        removed: vec![],
    }))
}

impl Core {
    // The stake goes and what the game returns comes in one step, so no other bet comes between.
    // The caller has checked that the player has the stake.
    pub(super) fn settle_bet(
        &mut self,
        uuid: PlayerUuid,
        stake: u64,
        returned: u64,
    ) -> (u64, Action) {
        let account = self.chips.account_mut(uuid);
        account.balance = (account.balance.saturating_sub(stake)).saturating_add(returned);
        (account.balance, saved(vec![account.clone()]))
    }

    // The new balance of the payer, or None when they have too few chips. One save holds both
    // accounts, so a crash can't keep only one side of the payment.
    pub(super) fn move_chips(
        &mut self,
        from: PlayerUuid,
        to: PlayerUuid,
        chips: u64,
    ) -> Option<(u64, Action)> {
        let payer = self.chips.account_mut(from);
        payer.balance = payer.balance.checked_sub(chips)?;
        let payer = payer.clone();
        let paid = self.chips.account_mut(to);
        paid.balance = paid.balance.saturating_add(chips);
        Some((payer.balance, saved(vec![payer, paid.clone()])))
    }

    // Err with the time until the next daily, which comes at midnight UTC.
    pub(super) fn claim_daily(
        &mut self,
        uuid: PlayerUuid,
        base: u32,
        now: Instant,
    ) -> Result<Daily, Duration> {
        let seconds = unix(self.wall_time(now));
        let day = u32::try_from(seconds / DAY_IN_SECONDS).unwrap_or(u32::MAX);
        let account = self.chips.account_mut(uuid);
        // The clock of the host can step back over midnight, so a claim of tomorrow counts too. A
        // later one comes from a wrong clock, and waiting for it could take years.
        let claimed = |last: &u32| last.checked_sub(day).is_some_and(|ahead| ahead <= 1);
        if let Some(last) = account.last_daily.filter(claimed) {
            let next = (u64::from(last) + 1) * DAY_IN_SECONDS;
            return Err(Duration::from_secs(next.saturating_sub(seconds)));
        }
        let in_a_row = (account.last_daily).is_some_and(|last| last.checked_add(1) == Some(day));
        account.streak = if in_a_row {
            account.streak.saturating_add(1)
        } else {
            1
        };
        account.last_daily = Some(day);
        let days_before = u64::from(account.streak.saturating_sub(1));
        let chips = u64::from(base) + (days_before * STREAK_BONUS).min(MOST_BONUS);
        account.balance = account.balance.saturating_add(chips);
        Ok(Daily {
            chips,
            streak: account.streak,
            balance: account.balance,
            save: saved(vec![account.clone()]),
        })
    }

    // Pays the guild members whom the bridge sees online for the time since the last pay.
    pub(super) fn chips_tick(&mut self, now: Instant) -> Vec<Action> {
        // The members of another guild do not count until an admin confirms it.
        let pays = self.settings.chips() && !self.guild_unconfirmed();
        let per_hour = (self.settings.chips_per_hour()).filter(|_| pays);
        let Some(per_hour) = per_hour else {
            self.chips.paid_at = None;
            return vec![];
        };
        let since = *self.chips.paid_at.get_or_insert(now);
        let online = now - since;
        if online < PAY_EVERY {
            return vec![];
        }
        self.chips.paid_at = Some(now);
        self.keep_member_list_newer(LIST_EVERY, now);
        let wall = self.wall_time(now);
        let mut members: Vec<PlayerUuid> = (self.last_seen.shown_online(ONLINE_FOR, wall))
            .filter(|uuid| !self.bridge_account.is(*uuid) && self.sees_online(*uuid))
            .collect();
        if members.is_empty() {
            return vec![];
        }
        members.sort();
        let written = members
            .into_iter()
            .map(|uuid| {
                let account = self.chips.account_mut(uuid);
                account.earn(online.min(LONGEST_PAID), per_hour);
                account.clone()
            })
            .collect();
        vec![saved(written)]
    }

    // From the highest balance to the lowest, and by name in a place. Only players who have an
    // account are on it, also those outside the guild.
    pub(super) fn chip_board(&self) -> Vec<ChipPlace> {
        let mut accounts: Vec<&ChipAccount> = self.chips.accounts.values().collect();
        accounts.sort_by_cached_key(|account| {
            let name = self.shown_name(&account.uuid).sort_key();
            (Reverse(account.balance), name)
        });
        let mut board: Vec<ChipPlace> = Vec::new();
        for (index, account) in accounts.into_iter().enumerate() {
            let place = match board.last() {
                Some(above) if above.balance == account.balance => above.place,
                _ => index + 1,
            };
            board.push(ChipPlace {
                uuid: account.uuid,
                balance: account.balance,
                place,
            });
        }
        board
    }
}
