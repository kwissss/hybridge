use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::{GracePeriod, PendingDemotion};
use crate::bridge::answer_style::thousands;
use crate::bridge::cards::{YELLOW, unix};
use crate::bridge::coleweight::top;
use crate::bridge::components::grouped;
use crate::bridge::posts::Owner;
use crate::bridge::{Action, Card, Core, PlayerUuid, Post, PostOutcome, PostTag, Rank};

// How long the officers' notice waits for the DMs and the demotions of a run.
const WAIT: Duration = Duration::from_secs(300);

const TITLE: &str = "Automatic ranks";
const WARNED: &str = "These members have a week to meet the Coleweight place of their rank again:";
const DEMOTED: &str = "These members lost the Coleweight place of their rank and moved down:";
const NO_DM: &str = "Hybridge couldn't send these members a DM:";

// What the officers hear of a run in one card.
struct Notice {
    since: Instant,
    warned: Vec<String>,
    demoted: Vec<String>,
    // The DMs that Discord has not answered.
    sent: HashMap<PostTag, PlayerUuid>,
    no_dm: Vec<PlayerUuid>,
}

#[derive(Default)]
pub(super) struct GraceNotices(Option<Notice>);

// Why the rank asks for more than the member has.
fn why(rank: &Rank, needed: u32, place: Option<u32>) -> String {
    let needed = top(needed);
    let own = match place {
        Some(place) => format!("yours is {}", thousands(place.into())),
        None => "your SkyBlock API is hidden, so nobody can see your place".into(),
    };
    format!("{rank} asks for a Coleweight place in {needed}, and {own}.")
}

impl Core {
    pub(in crate::bridge) fn warn_of_lost_place(
        &mut self,
        grace: &GracePeriod,
        place: Option<u32>,
        now: Instant,
    ) -> Vec<Action> {
        let rank = &grace.rank;
        let what = match place {
            Some(_) => format!("Get back into {}", top(grace.place)),
            None => "Turn the API on".into(),
        };
        let text = format!(
            "{} {what} by <t:{}:f>, or you lose the rank.",
            why(rank, grace.place, place),
            unix(grace.until)
        );
        let name = self.shown_name(&grace.uuid);
        let hidden = if place.is_none() {
            ", SkyBlock API hidden"
        } else {
            ""
        };
        let row = format!("{name} ({rank}{hidden})");
        self.grace_notice(now).warned.push(row);
        self.tell_member(grace.uuid, rank, &text, now)
    }

    pub(super) fn tell_of_demotion(
        &mut self,
        demotion: &PendingDemotion,
        now: Instant,
    ) -> Vec<Action> {
        let PendingDemotion {
            uuid,
            from,
            to,
            needed,
            place,
        } = demotion;
        let text = format!(
            "You moved from {from} to {to}. {}",
            why(from, *needed, *place)
        );
        let name = self.shown_name(uuid);
        let row = format!("{name} ({from} → {to})");
        self.grace_notice(now).demoted.push(row);
        self.tell_member(*uuid, to, &text, now)
    }

    fn grace_notice(&mut self, now: Instant) -> &mut Notice {
        self.rank_records.notices.0.get_or_insert_with(|| Notice {
            since: now,
            warned: vec![],
            demoted: vec![],
            sent: HashMap::new(),
            no_dm: vec![],
        })
    }

    fn tell_member(
        &mut self,
        uuid: PlayerUuid,
        rank: &Rank,
        text: &str,
        now: Instant,
    ) -> Vec<Action> {
        let Some(member) = self.link_of_uuid(uuid).map(|link| link.discord) else {
            self.grace_notice(now).no_dm.push(uuid);
            return vec![];
        };
        let card = Card::titled(&format!("Your guild rank {rank}"), text, YELLOW);
        let (tag, dm) = (self.posts).post(Owner::RankGrace, Post::Dm { member, card });
        self.grace_notice(now).sent.insert(tag, uuid);
        vec![dm]
    }

    pub(in crate::bridge) fn grace_dm_sent(&mut self, tag: PostTag, outcome: PostOutcome) {
        if let Some(notice) = &mut self.rank_records.notices.0
            && let Some(uuid) = notice.sent.remove(&tag)
            && outcome == PostOutcome::Failed
        {
            notice.no_dm.push(uuid);
        }
    }

    pub(in crate::bridge) fn grace_notice_tick(&mut self, now: Instant) -> Vec<Action> {
        let waits = self.rank_records.demotions_unconfirmed();
        match &self.rank_records.notices.0 {
            Some(notice) if (notice.sent.is_empty() && !waits) || now >= notice.since + WAIT => {
                self.post_grace_notice()
            }
            _ => vec![],
        }
    }

    pub(in crate::bridge) fn post_grace_notice(&mut self) -> Vec<Action> {
        let Some(notice) = self.rank_records.notices.0.take() else {
            return vec![];
        };
        let Some(channel) = self.access().officer_or_log_channel() else {
            return vec![];
        };
        let mut no_dm: Vec<_> = (notice.no_dm.iter())
            .map(|uuid| self.shown_name(uuid))
            .collect();
        no_dm.sort_by_key(|name| name.sort_key());
        let no_dm = no_dm.iter().map(ToString::to_string).collect();
        let groups = [
            (WARNED, notice.warned),
            (DEMOTED, notice.demoted),
            (NO_DM, no_dm),
        ];
        let groups: Vec<(String, Vec<String>)> = (groups.into_iter())
            .filter(|(_, rows)| !rows.is_empty())
            .map(|(heading, rows)| (heading.into(), rows))
            .collect();
        let text = grouped(&groups, TITLE.len() + "****\n".len());
        self.post_card(channel, Card::titled(TITLE, &text, YELLOW))
    }
}
