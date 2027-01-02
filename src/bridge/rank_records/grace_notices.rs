use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::{GracePeriod, PendingDemotion};
use crate::bridge::answer_style::{and_list, thousands};
use crate::bridge::cards::{RED, YELLOW, unix};
use crate::bridge::coleweight::top;
use crate::bridge::components::TEXT;
use crate::bridge::head_places::head_place;
use crate::bridge::link_message::progress_button;
use crate::bridge::posts::Owner;
use crate::bridge::{Action, Card, Core, PlayerUuid, Post, PostOutcome, PostTag};

// How long the officers' notice waits for the DMs and the demotions of a run.
const WAIT: Duration = Duration::from_secs(300);

const TITLE: &str = "### Members who no longer meet their rank";
const WARNED: &str = "-# They lose the rank in 7 days";
const DEMOTED: &str = "-# They moved to a lower rank";

// The officers' card names at most this many members who got no DM.
const NAMED: usize = 10;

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

// The sections of the officers' card with the first `shown` lines of both lists.
fn sections(notice: &Notice, no_dm: Option<&String>, shown: usize) -> Vec<String> {
    let total = notice.warned.len() + notice.demoted.len();
    let mut sections = vec![TITLE.to_string()];
    let mut room = shown;
    for (heading, rows) in [(WARNED, &notice.warned), (DEMOTED, &notice.demoted)] {
        let rows = &rows[..room.min(rows.len())];
        room -= rows.len();
        if !rows.is_empty() {
            sections.push(format!("{heading}\n{}", rows.join("\n")));
        }
    }
    if shown < total
        && let Some(last) = sections.last_mut()
    {
        last.push_str(&format!("\nand {} more.", total - shown));
    }
    sections.extend(no_dm.cloned());
    sections
}

fn fits(sections: &[String]) -> bool {
    let length: usize = (sections.iter()).map(|text| text.chars().count()).sum();
    length <= TEXT
}

// What the officers' card says about the members who got no DM.
fn no_dm_line(names: &[String]) -> Option<String> {
    let text = match names {
        [] => return None,
        [name] => format!("{name} a DM"),
        names => {
            let mut named = names[..names.len().min(NAMED)].to_vec();
            if names.len() > NAMED {
                named.push(format!("{} more", names.len() - NAMED));
            }
            format!("a DM to {}", and_list(&named))
        }
    };
    Some(format!("-# Hybridge couldn't send {text}."))
}

impl Core {
    pub(in crate::bridge) fn warn_of_lost_place(
        &mut self,
        grace: &GracePeriod,
        place: Option<u32>,
        now: Instant,
    ) -> Vec<Action> {
        let (rank, needed) = (&grace.rank, top(grace.place));
        let (why, what, hidden) = match place {
            Some(place) => (
                format!("you are #{}", thousands(place.into())),
                format!("get back into {needed}"),
                "",
            ),
            None => (
                "your SkyBlock API is hidden, so Hybridge can't see your place".into(),
                "turn the API on".into(),
                " · SkyBlock API hidden",
            ),
        };
        let until = unix(grace.until);
        let text = format!(
            "### You may lose your guild rank in {}\n\
             The rank {rank} needs a place in {needed} in Coleweight, but {why}.\n\
             To keep the rank, {what} by <t:{until}:f>, <t:{until}:R>.",
            self.guild_in_dm()
        );
        let row = self.grace_row(grace.uuid, &format!("{rank}{hidden}"));
        self.grace_notice(now).warned.push(row);
        self.tell_member(grace.uuid, YELLOW, text, now)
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
        let why = match place {
            Some(place) => format!("you are #{}", thousands((*place).into())),
            None => "your SkyBlock API is hidden".into(),
        };
        let text = format!(
            "### Your guild rank in {} is now {to}\n\
             You lost the rank {from}, because it needs a place in {} in Coleweight and {why}.",
            self.guild_in_dm(),
            top(*needed)
        );
        let row = self.grace_row(*uuid, &format!("{from} → {to}"));
        self.grace_notice(now).demoted.push(row);
        self.tell_member(*uuid, RED, text, now)
    }

    fn grace_row(&self, uuid: PlayerUuid, rank: &str) -> String {
        let (head, name) = (head_place(Some(uuid)), self.shown_name(&uuid));
        format!("{head}**{name}** · {rank}")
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
        color: u32,
        text: String,
        now: Instant,
    ) -> Vec<Action> {
        let Some(member) = self.link_of_uuid(uuid).map(|link| link.discord) else {
            self.grace_notice(now).no_dm.push(uuid);
            return vec![];
        };
        let (head, name) = (head_place(Some(uuid)), self.shown_name(&uuid));
        let sections = vec![text, format!("-# Linked account · {head}{name}")];
        let card = self.direct_message(color, sections, vec![progress_button()]);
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
        let no_dm: Vec<String> = no_dm.iter().map(ToString::to_string).collect();
        let no_dm = no_dm_line(&no_dm);
        let mut shown = notice.warned.len() + notice.demoted.len();
        let mut text = sections(&notice, no_dm.as_ref(), shown);
        while shown > 0 && !fits(&text) {
            shown -= 1;
            text = sections(&notice, no_dm.as_ref(), shown);
        }
        self.post_card(channel, Card::new(YELLOW, None, text, Vec::new()))
    }
}
