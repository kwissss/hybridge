// Discord and the guild as a role sync finds them: what each member has, who is in the guild, and
// what Discord answers. `role_sequences.rs` compares the core with it.
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::accounts::{forcelink, unlink_slash};
use super::auto_links::{directory_knows, link};
use super::panel::{open, panel_press};
use super::queries::INFO;
use super::replaced_links::last_name;
use super::role_answers::removed;
use super::role_queue::role_jobs;
use super::role_steps::{
    Change, HIGHEST, MEMBERS, PLAYERS, POSITIONS, Place, Saved, Step, SyncedRoles,
};
use super::roles::role;
use super::*;

pub(super) struct World {
    core: Core,
    now: Instant,
    pub roles: SyncedRoles,
    pub saved: Saved,
    pub has: BTreeMap<u64, BTreeSet<u64>>,
    places: [Place; 2],
    jobs: VecDeque<Action>,
    // The guild's first member list since the start came.
    listed: bool,
    // The guild commands that the bridge sent and that Hypixel has not answered.
    asked: BTreeSet<String>,
    manage_roles: bool,
    top: i64,
    off_server: BTreeSet<u64>,
    // A member who comes back to the server gets no join role again.
    was_off_server: BTreeSet<u64>,
    // The bridge takes no role that stopped being a join role.
    ever_join: BTreeSet<u64>,
    former_join: BTreeSet<u64>,
    // Join roles whose answer a crash lost, which staff must take.
    lost: BTreeSet<(u64, u64)>,
    // The roles that Discord refused to change since the bot's last change of access.
    refused: BTreeSet<(u64, u64)>,
    // The refused removals that no text named yet.
    unnamed: BTreeSet<(u64, u64)>,
    pub stopped: bool,
    problem: Option<String>,
}

fn access(manage_roles: bool, top: i64) -> Event {
    bot_access(BotAccess {
        manage_roles,
        manage_nicknames: true,
        top_role: top,
        role_positions: POSITIONS.map(|(id, at)| (role(id), at)).into(),
        ..BotAccess::default()
    })
}

fn started(roles: &SyncedRoles, saved: &Saved) -> (Core, Instant, Vec<Action>) {
    let kept = Kept {
        links: saved.links.clone(),
        given_join_roles: saved.given.clone(),
        waiting_role_removals: saved.waiting.clone(),
        player_names: directory_knows(&PLAYERS),
        ..Kept::default()
    };
    let (mut core, now) = connected_core_with((roles.settings(), kept));
    let mut actions = core.handle(access(true, HIGHEST), now);
    actions.extend(core.handle(Event::Tick, now));
    (core, now, actions)
}

impl World {
    pub(super) fn new(
        roles: SyncedRoles,
        saved: Saved,
        has: BTreeMap<u64, BTreeSet<u64>>,
        places: [Place; 2],
    ) -> Self {
        let (core, now, actions) = started(&roles, &saved);
        let mut world = Self {
            core,
            now,
            ever_join: roles.join.iter().copied().collect(),
            roles,
            saved,
            has,
            places,
            jobs: VecDeque::new(),
            listed: false,
            asked: BTreeSet::new(),
            manage_roles: true,
            top: HIGHEST,
            off_server: BTreeSet::new(),
            was_off_server: BTreeSet::new(),
            former_join: BTreeSet::new(),
            lost: BTreeSet::new(),
            refused: BTreeSet::new(),
            unnamed: BTreeSet::new(),
            stopped: false,
            problem: None,
        };
        world.take(actions);
        world
    }

    pub(super) fn step(&mut self, step: Step) -> Result<(), String> {
        match step {
            Step::Answer { failed, refused } => self.answer(failed, refused),
            Step::Change(change) => {
                let actions = self.change(change);
                self.take(actions);
            }
            Step::Crash(change, after) => {
                let mut actions = self.change(change);
                actions.truncate(after);
                self.take(actions);
                self.restart();
            }
            Step::Verified(id) => {
                self.roles.verified = id;
                self.set("verified_role", id.as_slice());
            }
            Step::GuildRoles(ids) => {
                self.roles.guild = ids.clone();
                self.set("guild_member_roles", &ids);
            }
            Step::JoinRoles(ids) => {
                let old = std::mem::replace(&mut self.roles.join, ids.clone());
                let join = &self.roles.join;
                (self.former_join).extend(old.iter().filter(|id| !join.contains(id)));
                self.ever_join.extend(join);
                self.set("join_roles", &ids);
            }
            Step::Stop => {
                self.stopped = true;
                self.press("roles:stop", &[]);
            }
            Step::Access { manage_roles, top } => self.access(manage_roles, top),
            Step::FirstList => self.first_list(),
            Step::Relist(moved) if self.listed => {
                for (place, moved) in self.places.iter_mut().zip(moved) {
                    *place = moved.unwrap_or(*place);
                }
                self.next_list();
            }
            Step::Relist(_) => {}
            Step::Restart => self.restart(),
            Step::Server { member } => self.changes_server(MEMBERS[member]),
        }
        self.problem.take().map_or(Ok(()), Err)
    }

    fn handle(&mut self, event: Event) {
        let actions = self.core.handle(event, self.now);
        self.take(actions);
    }

    fn set(&mut self, setting: &str, ids: &[u64]) {
        let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        self.press(&format!("set:discord.{setting}"), &ids);
    }

    // A panel that was open for hours takes no press, so each press has a new one.
    fn press(&mut self, control: &str, values: &[&str]) {
        open(&mut self.core, self.now);
        self.handle(panel_press(control, values, "b1"));
    }

    fn take(&mut self, actions: Vec<Action>) {
        for action in actions {
            self.forget_undone();
            match &action {
                Action::Save(Part::Links(links)) => self.saved.links = links.clone(),
                Action::Save(Part::GivenJoinRoles(given)) => self.saved.given = given.clone(),
                Action::Save(Part::WaitingRoleRemovals(waiting)) => {
                    self.saved.waiting = waiting.clone()
                }
                Action::SendInGame(text) => {
                    self.asked.insert(text.clone());
                }
                Action::Alert { card, .. } | Action::Audit { card, .. } => {
                    self.named(&card.sections.join("\n"))
                }
                Action::SyncRoles {
                    member,
                    add,
                    remove,
                    ..
                } => {
                    let asks = |id: &NonZeroU64| self.refused.contains(&(member.get(), id.get()));
                    if add.iter().chain(remove).any(asks) {
                        self.problem = Some(format!("a refused role goes again: {action:?}"));
                    }
                    if add.iter().any(|id| remove.contains(id)) {
                        self.problem = Some(format!("a role is given and taken: {action:?}"));
                    }
                    self.jobs.push_back(action);
                }
                _ => {}
            }
        }
    }

    // No text names a refused removal once the member should have the role again, so it can go again.
    fn forget_undone(&mut self) {
        let undone: Vec<(u64, u64)> = (self.unnamed.iter().copied())
            .filter(|(member, id)| self.wanted(*member).contains(id))
            .collect();
        for refusal in undone {
            self.unnamed.remove(&refusal);
            self.refused.remove(&refusal);
        }
    }

    fn named(&mut self, text: &str) {
        if !text.contains("Discord refused to") {
            return;
        }
        let links = &self.saved.links;
        self.unnamed.retain(|&(member, id)| {
            let linked = links.iter().find(|link| link.discord.get() == member);
            let named = text.contains(&format!("<@{member}>"))
                || linked.is_some_and(|link| text.contains(PLAYERS[player_of(link)]));
            !(named && text.contains(&format!("<@&{id}>")))
        });
    }

    fn change(&mut self, change: Change) -> Vec<Action> {
        let event = match change {
            Change::Link { member, player } => {
                let member = MEMBERS[member].to_string();
                forcelink(3, &[ADMIN_ROLE], &member, PLAYERS[player])
            }
            Change::Unlink { member } => unlink_slash(MEMBERS[member], "", &[]),
            // Before the first member list, the model does not know what the core makes of a line.
            Change::Guild { .. } if !self.listed => return Vec::new(),
            Change::Guild { player, leaves } => {
                let (place, said) = match self.places[player] {
                    Place::Outside => (Place::New, "joined the guild!"),
                    _ if leaves => (Place::Outside, "left the guild!"),
                    Place::Officer => (Place::Member, "was demoted from Officer to Member"),
                    _ => (Place::Officer, "was promoted from Member to Officer"),
                };
                self.places[player] = place;
                line(&format!("[VIP] {} {said}", PLAYERS[player]))
            }
        };
        self.core.handle(event, self.now)
    }

    pub(super) fn answer(&mut self, failed: u8, refused: u8) {
        let Some(job) = self.jobs.pop_front() else {
            return;
        };
        let Action::SyncRoles {
            member,
            add,
            remove,
            in_run,
            ..
        } = &job
        else {
            panic!("not a role sync: {job:?}");
        };
        let of = member.get();
        if self.off_server.contains(&of) {
            self.handle(Event::MemberSynced {
                member: *member,
                in_run: *in_run,
                outcome: SyncOutcome::NotOnServer,
            });
            self.handle(Event::RoleJobDone);
            return;
        }
        let (manage_roles, top) = (self.manage_roles, self.top);
        let result = |id: u64| {
            let (bit, at) = (POSITIONS.iter().enumerate())
                .find_map(|(bit, &(of, at))| (of == id).then_some((bit, at)))
                .expect("a role of the server");
            if !manage_roles || at >= top || refused >> bit & 1 == 1 {
                RoleResult::Refused
            } else if failed >> bit & 1 == 1 {
                RoleResult::Failed
            } else {
                RoleResult::Done
            }
        };
        let has = self.has.entry(of).or_default();
        for (ids, gives) in [(add, true), (remove, false)] {
            for id in ids.iter().map(|id| id.get()) {
                match result(id) {
                    RoleResult::Done if gives => {
                        has.insert(id);
                    }
                    RoleResult::Done => {
                        has.remove(&id);
                    }
                    RoleResult::Refused => {
                        self.refused.insert((of, id));
                        if !gives {
                            self.unnamed.insert((of, id));
                        }
                    }
                    RoleResult::Failed => {}
                }
            }
        }
        self.forget_undone();
        self.handle(role_answer(&job, result));
        self.handle(Event::RoleJobDone);
    }

    // Discord does all the jobs, and the jobs that its answers bring.
    pub(super) fn settle(&mut self) -> Result<(), String> {
        for _ in 0..200 {
            if self.jobs.is_empty() {
                return self.problem.take().map_or(Ok(()), Err);
            }
            self.answer(0, 0);
        }
        Err("the role jobs have no end".into())
    }

    fn access(&mut self, manage_roles: bool, top: i64) {
        if (manage_roles, top) != (self.manage_roles, self.top) {
            self.refused.clear();
        }
        (self.manage_roles, self.top) = (manage_roles, top);
        self.handle(access(manage_roles, top));
        let jobs = self.jobs.len();
        // The access also comes before each slash command and press.
        self.handle(access(manage_roles, top));
        if self.jobs.len() != jobs {
            self.problem = Some("an access without a change sends a role job".into());
        }
    }

    fn list(&mut self) {
        for place in &mut self.places {
            if *place == Place::New {
                *place = Place::Member;
            }
        }
        let mut list = vec![
            "-----------------------------------------------------".to_string(),
            "Guild Name: Quiet Harbor Lanterns".into(),
            "                             -- Guild Master --".into(),
            "[VIP+] TIDEWATERRRRRRRR ●  ".into(),
        ];
        let mut total = 1;
        for (rank, shown) in [(Place::Officer, "Officer"), (Place::Member, "Member")] {
            let names: Vec<String> = (self.places.iter().zip(PLAYERS))
                .filter(|(place, _)| **place == rank)
                .map(|(_, name)| format!("[VIP] {name} ●  "))
                .collect();
            if !names.is_empty() {
                total += names.len();
                list.push(format!("                             -- {shown} --"));
                list.push(names.concat());
            }
        }
        list.push(format!("Total Members: {total}"));
        list.push("Online Members: 1".into());
        list.push("-----------------------------------------------------".into());
        for text in list {
            self.handle(line(&text));
        }
        self.handle(last_name());
        self.asked.remove("g members");
        self.listed = true;
    }

    pub(super) fn first_list(&mut self) {
        if !self.listed {
            self.list();
        }
    }

    // The bridge reads the list every 6 hours, after the guild's info, and after a setting changes.
    pub(super) fn next_list(&mut self) {
        if self.asked.contains("g members") {
            self.list();
        }
        self.now += Duration::from_secs(6 * 3600);
        for _ in 0..60 {
            self.now += Duration::from_secs(1);
            self.handle(Event::Tick);
            if self.asked.remove("g info") {
                for text in INFO {
                    self.handle(line(text));
                }
            }
            if self.asked.contains("g members") {
                return self.list();
            }
        }
        // Without a synced role, the bridge does not need the list.
        if !self.roles.current().is_empty() {
            self.problem = Some("the bridge reads no member list".into());
        }
    }

    pub(super) fn restart(&mut self) {
        let unanswered: BTreeSet<(u64, u64)> = (self.jobs.drain(..))
            .flat_map(|job| match job {
                Action::SyncRoles { member, add, .. } => (add.into_iter())
                    .map(|id| (member.get(), id.get()))
                    .collect(),
                _ => Vec::new(),
            })
            .collect();
        for (member, id) in unanswered {
            let link = (self.saved.links.iter()).find(|link| link.discord.get() == member);
            let recorded =
                link.is_some_and(|link| self.saved.given.contains(&(link.uuid, role(id))));
            let has = self.has.get(&member).is_some_and(|has| has.contains(&id));
            if has && self.ever_join.contains(&id) && !recorded && !self.saved.leaves(member, id) {
                self.lost.insert((member, id));
            }
        }
        let (core, now, actions) = started(&self.roles, &self.saved);
        (self.core, self.now) = (core, now);
        (self.manage_roles, self.top, self.listed) = (true, HIGHEST, false);
        self.refused.clear();
        self.unnamed.clear();
        self.asked.clear();
        self.take(actions);
    }

    fn changes_server(&mut self, member: u64) {
        if self.off_server.contains(&member) {
            while !self.jobs.is_empty() {
                self.answer(0, 0);
            }
            self.off_server.remove(&member);
        } else {
            self.off_server.insert(member);
            self.was_off_server.insert(member);
            self.has.remove(&member);
        }
    }

    pub(super) fn all_on_server(&mut self) {
        self.off_server.clear();
    }

    fn wanted(&self, member: u64) -> BTreeSet<u64> {
        (self.saved.links.iter())
            .find(|link| link.discord.get() == member)
            .map(|link| self.roles.wanted(self.places[player_of(link)]))
            .unwrap_or_default()
    }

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

fn player_of(of: &Link) -> usize {
    (PLAYERS.iter())
        .position(|player| link(1, player).uuid == of.uuid)
        .expect("a player of the model")
}
