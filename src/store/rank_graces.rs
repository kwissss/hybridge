use super::{ReadError, Store, player_uuid, time, unix};
use crate::bridge::{GivenRank, GracePeriod, PendingDemotion, Rank, RowChanges};

impl Store {
    pub(super) fn ranks_adopted(&self) -> Result<bool, ReadError> {
        let row = self.single(
            "whether the ranks were adopted",
            "SELECT 1 FROM ranks_adopted",
            |_| Ok(()),
        )?;
        Ok(row.is_some())
    }

    pub(super) fn save_ranks_adopted(&self, adopted: bool) -> rusqlite::Result<()> {
        self.write("whether the ranks were adopted", |transaction| {
            transaction.execute("DELETE FROM ranks_adopted", [])?;
            if adopted {
                transaction.execute("INSERT INTO ranks_adopted (id) VALUES (1)", [])?;
            }
            Ok(())
        })
    }

    pub(super) fn given_ranks(&self) -> Result<Vec<GivenRank>, ReadError> {
        self.rows(
            "the given ranks",
            "SELECT uuid, rank FROM given_ranks ORDER BY uuid",
            [],
            |row| {
                let rank = Rank::from(row.get::<_, String>(1)?);
                Ok(player_uuid(row.get(0)?).map(|uuid| GivenRank { uuid, rank }))
            },
        )
    }

    pub(super) fn save_given_ranks(&self, changes: &RowChanges<GivenRank>) -> rusqlite::Result<()> {
        self.save_rows(
            "the given ranks",
            "given_ranks",
            "INSERT INTO given_ranks (uuid, rank) VALUES (?1, ?2) \
             ON CONFLICT (uuid) DO UPDATE SET rank = excluded.rank",
            changes,
            |row| (row.uuid, row.rank.as_str()),
        )
    }

    pub(super) fn grace_periods(&self) -> Result<Vec<GracePeriod>, ReadError> {
        self.rows(
            "the grace periods",
            "SELECT uuid, rank, global_place, until, met FROM grace_periods ORDER BY uuid",
            [],
            |row| {
                let rank = Rank::from(row.get::<_, String>(1)?);
                let (place, until) = (row.get(2)?, time(row.get(3)?));
                let met = row.get::<_, Option<i64>>(4)?.map(time);
                Ok(player_uuid(row.get(0)?).map(|uuid| GracePeriod {
                    uuid,
                    rank,
                    place,
                    until,
                    met,
                }))
            },
        )
    }

    pub(super) fn save_grace_periods(
        &self,
        changes: &RowChanges<GracePeriod>,
    ) -> rusqlite::Result<()> {
        self.save_rows(
            "the grace periods",
            "grace_periods",
            "INSERT INTO grace_periods (uuid, rank, global_place, until, met) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (uuid) DO UPDATE SET rank = excluded.rank, \
             global_place = excluded.global_place, until = excluded.until, met = excluded.met",
            changes,
            |row| {
                let (until, met) = (unix(row.until), row.met.map(unix));
                (row.uuid, row.rank.as_str(), row.place, until, met)
            },
        )
    }

    pub(super) fn pending_demotions(&self) -> Result<Vec<PendingDemotion>, ReadError> {
        self.rows(
            "the pending demotions",
            "SELECT uuid, from_rank, to_rank, needed, global_place FROM pending_demotions \
             ORDER BY uuid",
            [],
            |row| {
                let from = Rank::from(row.get::<_, String>(1)?);
                let to = Rank::from(row.get::<_, String>(2)?);
                let (needed, place) = (row.get(3)?, row.get(4)?);
                Ok(player_uuid(row.get(0)?).map(|uuid| PendingDemotion {
                    uuid,
                    from,
                    to,
                    needed,
                    place,
                }))
            },
        )
    }

    pub(super) fn save_pending_demotions(
        &self,
        changes: &RowChanges<PendingDemotion>,
    ) -> rusqlite::Result<()> {
        self.save_rows(
            "the pending demotions",
            "pending_demotions",
            "INSERT INTO pending_demotions (uuid, from_rank, to_rank, needed, global_place) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (uuid) DO UPDATE SET from_rank = excluded.from_rank, \
             to_rank = excluded.to_rank, needed = excluded.needed, \
             global_place = excluded.global_place",
            changes,
            |row| {
                let (from, to) = (row.from.as_str(), row.to.as_str());
                (row.uuid, from, to, row.needed, row.place)
            },
        )
    }
}
