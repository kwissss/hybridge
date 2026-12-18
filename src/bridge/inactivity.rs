use std::num::NonZeroU64;
use std::time::{Instant, SystemTime};

use super::answer_style::duration;
use super::cards::{GREEN, YELLOW, notification, unix};
use super::commands::Level;
use super::directory::{Player, Unknown};
use super::panel_pages::Area;
use super::{Action, Card, Chat, Core, Link, Part, durations};

const LINK_FIRST: &str = "Link your Minecraft account first, with /link on Discord.";

// A linked member's note to the officers that they are away until a time.
#[derive(Debug, Clone, PartialEq)]
pub struct InactivityNotice {
    pub member: NonZeroU64,
    // Empty when the member gave no reason.
    pub reason: String,
    pub until: SystemTime,
}

// A changed notice: the answer in the game, the answer on Discord, and what follows.
pub(super) struct NoticeChange {
    pub(super) line: String,
    pub(super) text: String,
    pub(super) actions: Vec<Action>,
}

// An in-game !inactivity or !back, which waits for the UUID of the line's author.
pub(super) enum NoticeRequest {
    Set { length: String, reason: String },
    End { player: Option<String> },
}

impl Core {
    pub(super) fn notice_from_game(
        &mut self,
        author: &str,
        request: NoticeRequest,
        chat: Chat,
        now: Instant,
    ) -> Vec<Action> {
        self.inactivity_finding.push(author, (request, chat));
        self.find_uuid(author, now)
    }

    pub(super) fn notice_author_found(
        &mut self,
        request: NoticeRequest,
        chat: Chat,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        let changed = match found {
            Ok(author) => {
                let link = self.link_of_uuid(author.uuid).cloned();
                match request {
                    NoticeRequest::Set { length, reason } => {
                        self.set_inactivity(link, &length, &reason, now)
                    }
                    // A command from the game runs at the Everyone level.
                    NoticeRequest::End { player } => {
                        self.end_inactivity(link, player, Level::Everyone, "")
                    }
                }
            }
            Err(unknown) => Err(unknown.text()),
        };
        self.notice_answer_in_game(chat, changed, now)
    }

    pub(super) fn notice_answer_in_game(
        &mut self,
        chat: Chat,
        changed: Result<NoticeChange, String>,
        now: Instant,
    ) -> Vec<Action> {
        match changed {
            Ok(changed) => {
                let mut actions = self.reply_in_game(chat, changed.line, now);
                actions.extend(changed.actions);
                actions
            }
            Err(text) => self.reply_in_game(chat, text, now),
        }
    }

    pub(super) fn inactivity_notice(&self, member: NonZeroU64) -> Option<&InactivityNotice> {
        self.inactivity_notices
            .iter()
            .find(|notice| notice.member == member)
    }

    pub(super) fn set_inactivity(
        &mut self,
        link: Option<Link>,
        length: &str,
        reason: &str,
        now: Instant,
    ) -> Result<NoticeChange, String> {
        let link = link.ok_or(LINK_FIRST)?;
        let length = durations::parse(length).ok_or(durations::UNREADABLE)?;
        // The purge skips members who are away, so a notice needs an end that admins accept.
        let longest = self.settings.max_inactivity();
        if length > longest {
            return Err(format!(
                "The longest inactivity notice is {}. Pick a shorter one.",
                duration(longest)
            ));
        }
        let until = self.wall_time(now) + length;
        self.inactivity_notices
            .retain(|notice| notice.member != link.discord);
        self.inactivity_notices.push(InactivityNotice {
            member: link.discord,
            reason: reason.into(),
            until,
        });
        let ends = format!("<t:{}:f>", unix(until));
        let mut fields = vec![("Until".to_string(), ends.clone())];
        if !reason.is_empty() {
            fields.push(("Reason".into(), reason.into()));
        }
        let player = self.link_name(&link);
        let text = format!("{player} is away");
        let post = notification(&text, Some(player), YELLOW).with_facts(fields);
        Ok(NoticeChange {
            line: format!("Inactivity notice set for {}.", duration(length)),
            text: format!(
                "Inactivity notice set for {}, until {ends}.",
                duration(length)
            ),
            actions: self.inactivity_changed(post),
        })
    }

    // Without a player, the member ends their own notice. Officers can remove any notice.
    pub(super) fn end_inactivity(
        &mut self,
        link: Option<Link>,
        player: Option<String>,
        level: Level,
        officer: &str,
    ) -> Result<NoticeChange, String> {
        let own = |link: &Option<Link>, player: &str| {
            link.as_ref()
                .is_some_and(|link| self.uuid_of(player) == Some(link.uuid))
        };
        let (target, text, post) = match player.filter(|player| !own(&link, player)) {
            Some(player) => {
                if level < Level::Officer {
                    return Err(
                        "Only officers can end the inactivity notice of another player.".into(),
                    );
                }
                let target = self.link_of_player(&player).cloned();
                let target = target
                    .filter(|target| self.inactivity_notice(target.discord).is_some())
                    .ok_or(format!(
                        "{player} has no inactivity notice. Check the name, or see who is away \
                         on the Members page."
                    ))?;
                let name = self.link_name(&target).to_string();
                let text = format!("Removed the inactivity notice of {name}.");
                let post = format!("{officer} removed the inactivity notice of {name}");
                (target, text, notification(&post, Some(&name), YELLOW))
            }
            None => {
                let link = link.ok_or(LINK_FIRST)?;
                if self.inactivity_notice(link.discord).is_none() {
                    return Err(
                        "You have no inactivity notice. Set one with the inactivity \
                                command before you go away."
                            .into(),
                    );
                }
                let name = self.link_name(&link);
                let post = notification(&format!("{name} is back"), Some(name), GREEN);
                (link, "Your inactivity notice ended.".into(), post)
            }
        };
        self.inactivity_notices
            .retain(|notice| notice.member != target.discord);
        Ok(NoticeChange {
            line: text.clone(),
            text,
            actions: self.inactivity_changed(post),
        })
    }

    fn inactivity_changed(&mut self, post: Card) -> Vec<Action> {
        let mut actions = vec![Action::Save(Part::InactivityNotices(
            self.inactivity_notices.clone(),
        ))];
        if let Some(channel) = self.settings.officer_channel() {
            actions.extend(self.post_now(channel, post));
        }
        actions.extend(self.redraw_panels(|area| area == Area::Members));
        actions
    }

    pub(super) fn expire_inactivity_notices(&mut self, now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let before = self.inactivity_notices.len();
        self.inactivity_notices.retain(|notice| notice.until > wall);
        if self.inactivity_notices.len() == before {
            return vec![];
        }
        let mut actions = vec![Action::Save(Part::InactivityNotices(
            self.inactivity_notices.clone(),
        ))];
        actions.extend(self.redraw_panels(|area| area == Area::Members));
        actions
    }
}
