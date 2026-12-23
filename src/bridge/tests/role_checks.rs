// The checks that a role sync ended as the model of `role_world.rs` says.
use super::accounts::{forcelink, unlink_slash};
use super::role_answers::removed;
use super::role_queue::role_jobs;
use super::role_steps::{MEMBERS, PLAYERS, Place, SyncedRoles};
use super::role_world::{World, player_of};
use super::*;

impl World {
    // `leaving` allows the roles that the bridge still knows it must take.
    pub(super) fn wrong_role(&self, leaving: bool) -> Result<(), String> {
        let current = self.roles.current();
        for member in MEMBERS {
            let has = self.has.get(&member).cloned().unwrap_or_default();
            let wanted = self.wanted(member);
            let missing: Vec<&u64> = (wanted.difference(&has))
                .filter(|id| {
                    !(self.was_off_server.contains(&member) && self.roles.join.contains(id))
                })
                .collect();
            let extra: Vec<&u64> = (has.difference(&wanted))
                .filter(|&&id| !(leaving && self.saved.leaves(member, id)))
                .filter(|&&id| !self.lost.contains(&(member, id)))
                .filter(|id| !self.former_join.contains(id))
                .filter(|id| current.contains(id) || !self.ever_join.contains(id))
                .collect();
            if !missing.is_empty() || !extra.is_empty() {
                return Err(format!(
                    "member {member} misses {missing:?} and keeps {extra:?}, places {:?}, {:?}",
                    self.places, self.saved
                ));
            }
        }
        Ok(())
    }

    // Staff must learn of each refused role that stays on a member who should not have it.
    pub(super) fn silent_refusal(&self) -> Result<(), String> {
        let silent = self.unnamed.iter().find(|(member, id)| {
            self.has.get(member).is_some_and(|has| has.contains(id))
                && !self.wanted(*member).contains(id)
        });
        silent.map_or(Ok(()), |(member, id)| {
            Err(format!(
                "no text names role {id}, which member {member} keeps"
            ))
        })
    }

    // Staff now give each join role by hand, and the bridge must take none of them.
    pub(super) fn role_taken_twice(&mut self) -> Result<(), String> {
        for link in self.saved.links.clone() {
            let player = player_of(&link);
            if self.places[player] != Place::Outside {
                continue;
            }
            let member = link.discord.to_string();
            let again = forcelink(3, &[ADMIN_ROLE], &member, PLAYERS[player]);
            let mut jobs = role_jobs(self.core.handle(again, self.now));
            let unlink = unlink_slash(link.discord.get(), "", &[]);
            jobs.extend(role_jobs(self.core.handle(unlink, self.now)));
            let synced = SyncedRoles {
                join: Vec::new(),
                ..self.roles.clone()
            };
            for id in &self.roles.join {
                if !synced.current().contains(id) && removed(&jobs, *id) {
                    return Err(format!("the join role {id} goes a second time: {jobs:?}"));
                }
            }
        }
        Ok(())
    }
}
