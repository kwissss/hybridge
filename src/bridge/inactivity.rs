use std::num::NonZeroU64;
use std::time::{Instant, SystemTime};

use super::answer_style::duration;
use super::cards::{GREEN, YELLOW, notification, unix};
use super::commands::Level;
use super::discord_text::OutsideText;
use super::{Action, Card, Core, Link, Part, durations};

const LINK_FIRST: &str = "Link your Minecraft account first, with /link on Discord.";

// The reason shows as one line of small text on the member card.
pub(super) const LONGEST_REASON: u16 = 100;

// A linked member's note to the officers that they are away until a time.
#[derive(Debug, Clone, PartialEq)]
pub struct InactivityNotice {
    pub member: NonZeroU64,
    // Empty when the member gave no reason.
    pub reason: String,
    pub until: SystemTime,
}

#[derive(Default)]
pub struct InactivityNotices {
    list: Vec<InactivityNotice>,
}

impl InactivityNotices {
    pub fn new(list: Vec<InactivityNotice>) -> Self {
        Self { list }
    }

    fn of(&self, member: NonZeroU64) -> Option<&InactivityNotice> {
        self.list.iter().find(|notice| notice.member == member)
    }

    // A member has one notice, so a new one replaces theirs.
    fn set(&mut self, notice: InactivityNotice) {
        self.remove(notice.member);
        self.list.push(notice);
    }

    fn remove(&mut self, member: NonZeroU64) {
        self.list.retain(|notice| notice.member != member);
    }

    // Whether a notice ended.
    fn expire(&mut self, wall: SystemTime) -> bool {
        let before = self.list.len();
        self.list.retain(|notice| notice.until > wall);
        self.list.len() < before
    }

    fn save(&self) -> Action {
        Action::Save(Part::InactivityNotices(self.list.clone()))
    }
}

// A changed notice: the answer in the game, the answer on Discord, and what follows.
pub(super) struct NoticeChange {
    pub(super) line: String,
    pub(super) text: String,
    pub(super) actions: Vec<Action>,
}

impl Core {
    pub(super) fn inactivity_notice(&self, member: NonZeroU64) -> Option<&InactivityNotice> {
        self.inactivity_notices.of(member)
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
        let reason = reason.split_whitespace().collect::<Vec<_>>().join(" ");
        if reason.chars().count() > usize::from(LONGEST_REASON) {
            return Err(format!(
                "The reason is too long. Shorten it to {LONGEST_REASON} characters or fewer."
            ));
        }
        // The purge skips members who are away, so a notice needs an end that admins accept.
        let longest = self.settings.max_inactivity();
        if length > longest {
            return Err(format!(
                "The longest inactivity notice is {}. Pick a shorter one.",
                duration(longest)
            ));
        }
        let until = self.wall_time(now) + length;
        self.inactivity_notices.set(InactivityNotice {
            member: link.discord,
            reason: reason.clone(),
            until,
        });
        let ends = format!("<t:{}:f>", unix(until));
        let mut fields = vec![("Until".to_string(), ends.clone())];
        if !reason.is_empty() {
            fields.push(("Reason".into(), OutsideText::from(reason).to_string()));
        }
        let text = format!("{} is away", self.link_name(&link).plain());
        let post = notification(&text, Some(link.uuid), YELLOW).with_facts(fields);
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
                    return Err("Only officers can end another player's notice.".into());
                }
                let target = self.link_of_player(&player).cloned();
                let target = target
                    .filter(|target| self.inactivity_notice(target.discord).is_some())
                    .ok_or(format!(
                        "{player} has no inactivity notice. Check the name, or see who is away \
                         on the Members page."
                    ))?;
                let name = self.link_name(&target).plain().to_string();
                let text = format!("Removed the inactivity notice of {name}.");
                let post = format!("{officer} removed the inactivity notice of {name}");
                let post = notification(&post, Some(target.uuid), YELLOW);
                (target, text, post)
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
                let post =
                    notification(&format!("{} is back", name.plain()), Some(link.uuid), GREEN);
                (link, "Your inactivity notice ended.".into(), post)
            }
        };
        self.inactivity_notices.remove(target.discord);
        Ok(NoticeChange {
            line: text.clone(),
            text: OutsideText::from(&text).to_string(),
            actions: self.inactivity_changed(post),
        })
    }

    fn inactivity_changed(&mut self, post: Card) -> Vec<Action> {
        let mut actions = vec![self.inactivity_notices.save()];
        if let Some(channel) = self.settings.officer_channel() {
            actions.extend(self.post_card(channel, post));
        }
        actions
    }

    pub(super) fn expire_inactivity_notices(&mut self, now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        if !self.inactivity_notices.expire(wall) {
            return vec![];
        }
        vec![self.inactivity_notices.save()]
    }
}
