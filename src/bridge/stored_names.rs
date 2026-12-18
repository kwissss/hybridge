use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::directory::{Missing, Player, Unknown};
use super::embeds::{RED, YELLOW, alert};
use super::{Action, Core, Link, Part, Refusal};

// A row from before it held the UUID, under the name that it held. Nothing matches it by that
// name: it waits apart until the player directory finds the UUID.
#[derive(Debug, Clone, PartialEq)]
pub struct OldRow {
    pub name: String,
    pub kind: OldKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OldKind {
    Link(NonZeroU64),
    LinkNotice(NonZeroU64),
    Refusal {
        member: NonZeroU64,
        named: Option<String>,
    },
    // With the time left at start.
    Mute(Duration),
}

fn described(kind: &OldKind) -> String {
    match kind {
        OldKind::Link(member) => format!("the link of <@{member}>"),
        OldKind::LinkNotice(member) => format!("the auto-link notice of <@{member}>"),
        OldKind::Refusal { member, .. } => format!("the auto-link refusal of <@{member}>"),
        OldKind::Mute(_) => "a game mute".into(),
    }
}

impl Core {
    pub(super) fn convert_stored_names(&mut self, now: Instant) -> Vec<Action> {
        let mut names: Vec<String> = self
            .old_rows
            .iter()
            .map(|row| row.name.to_ascii_lowercase())
            .collect();
        names.sort();
        names.dedup();
        names
            .into_iter()
            .flat_map(|name| self.find_uuid(&name, now))
            .collect()
    }

    // Without a player of the name, the rows go. Without an answer, they wait in the store for
    // the next start.
    pub(super) fn stored_found(
        &mut self,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        let player = match &found {
            Ok(player) => &player.name,
            Err(unknown) => &unknown.name,
        };
        let rows: Vec<OldRow> = self
            .old_rows
            .extract_if(.., |row| row.name.eq_ignore_ascii_case(player))
            .collect();
        let unknown = match found {
            Ok(player) => return self.convert(rows, &player.uuid, now),
            Err(unknown) => unknown,
        };
        let player = &unknown.name;
        if unknown.missing == Missing::Unavailable {
            self.old_rows.extend(rows);
            let text = format!(
                "Hybridge could not find the UUID of {player}, so the links and mutes that it kept under that name do nothing until the next start tries again. {}",
                unknown.text()
            );
            return vec![Action::alert(alert(text, YELLOW))];
        }
        let mut dropped: Vec<String> = rows.iter().map(|row| described(&row.kind)).collect();
        let last = dropped.pop().unwrap_or_default();
        let list = match dropped.is_empty() {
            true => last,
            false => format!("{} and {last}", dropped.join(", ")),
        };
        let text = format!(
            "Hybridge dropped {list}, which it kept under the name {player}, because Mojang knows no player of that name."
        );
        vec![Action::alert(alert(text, RED)), self.save_old_rows(now)]
    }

    // A mute's time left counts from the start, and the store counts it from now.
    fn save_old_rows(&self, now: Instant) -> Action {
        let gone = now.duration_since(self.started.unwrap_or(now));
        let rows = self.old_rows.iter().filter_map(|row| match row.kind {
            OldKind::Mute(left) => Some(OldRow {
                kind: OldKind::Mute(left.checked_sub(gone)?),
                ..row.clone()
            }),
            _ => Some(row.clone()),
        });
        Action::Save(Part::OldRows(rows.collect()))
    }

    // A link or notice that the member or the player got since then wins.
    fn convert(&mut self, rows: Vec<OldRow>, uuid: &str, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        let (mut links, mut notices, mut mutes) = (false, false, false);
        for row in rows {
            let link = |discord| Link {
                discord,
                uuid: uuid.into(),
                minecraft: row.name.clone(),
            };
            match row.kind {
                OldKind::Link(member)
                    if self.links.of_discord(member).is_none()
                        && self.link_of_uuid(uuid).is_none() =>
                {
                    let link = link(member);
                    self.links.links.push(link.clone());
                    actions.extend(self.sync_link(&link));
                    links = true;
                }
                OldKind::LinkNotice(member)
                    if !self.auto_links.notices.iter().any(|n| n.discord == member) =>
                {
                    self.auto_links.notices.push(link(member));
                    notices = true;
                }
                OldKind::Refusal { member, named } if self.auto_links.refusal(uuid).is_none() => {
                    actions.push(self.auto_links.add_refusal(Refusal {
                        uuid: uuid.into(),
                        member,
                        named,
                    }));
                }
                OldKind::Mute(left) => {
                    let until = self.started.unwrap_or(now) + left;
                    if now < until {
                        self.mutes.until.insert(uuid.into(), until);
                        mutes = true;
                    }
                }
                _ => {}
            }
        }
        if links {
            actions.push(self.save_links());
        }
        if notices {
            actions.push(Action::Save(Part::LinkNotices(
                self.auto_links.notices.clone(),
            )));
        }
        if mutes {
            actions.push(self.save_mutes(now));
        }
        actions.push(self.save_old_rows(now));
        actions
    }
}
