use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::{GREEN, RED, YELLOW, unix};
use super::chat_line::Invitation;
use super::commands::invitation::accept_button;
use super::directory::{Announcement, Waiting};
use super::discord_text::OutsideText;
use super::editable_post::EditablePost;
use super::posts::Owner;
use super::{Action, AlertKind, Card, Core, MessageRef, PlayerUuid, PostTag};

// Hypixel ends an invitation after this long.
pub(super) const INVITATION_TIME: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Copy)]
enum Shown {
    Open,
    Joined,
    Expired,
}

// The card of an invitation that is still open.
struct Posted {
    invitation: Invitation,
    // The inviter's, once the player directory knows it.
    uuid: Option<PlayerUuid>,
    // None for an invitation from while the account was offline, because Hypixel gives no time. Its
    // name can be the Guild Master's, so the card names nobody.
    until: Option<Instant>,
    post: EditablePost,
}

#[derive(Default)]
pub(super) struct InvitationCards {
    posted: Vec<Posted>,
    // The cards that wait for the UUID of their inviter.
    pub(super) finding: Waiting<PostTag>,
}

impl Core {
    fn invitation_card(&self, posted: &Posted, shown: Shown) -> Card {
        let guild = &posted.invitation.guild;
        let (heading, color, buttons, time) = match shown {
            Shown::Open => (
                format!(
                    "{guild} invited the bridge account\nPress Accept only if this is your guild, because the bridge account then joins it."
                ),
                YELLOW,
                vec![accept_button(&posted.invitation)],
                Some("Expires"),
            ),
            Shown::Joined => (
                format!("The bridge account joined {guild}"),
                GREEN,
                vec![],
                None,
            ),
            Shown::Expired => (
                format!("The invitation from {guild} expired"),
                RED,
                vec![],
                Some("Expired"),
            ),
        };
        let small = match posted.until {
            Some(until) => {
                let inviter = &posted.invitation.inviter;
                let time = time.map(|word| {
                    let at = unix(self.wall_time(until));
                    format!(" · {word} <t:{at}:R>")
                });
                format!("Invited by {inviter}{}", time.unwrap_or_default())
            }
            None => "Sent while the bridge account was offline".into(),
        };
        let section = format!("### {heading}\n-# {small}");
        Card::in_depth(color, posted.uuid, vec![section], buttons)
    }

    // Asks the admins, because only they know whether the guild is theirs.
    pub(super) fn ask_about_invitation(
        &mut self,
        invitation: &Invitation,
        until: Option<Instant>,
        now: Instant,
    ) -> Vec<Action> {
        let inviter = &invitation.inviter.name;
        let uuid = until.and_then(|_| self.uuid_of(inviter));
        let tag = self.posts.tag(Owner::Invitation);
        let posted = Posted {
            invitation: invitation.clone(),
            uuid,
            until,
            post: EditablePost::new(tag),
        };
        let card = self.invitation_card(&posted, Shown::Open);
        self.invitation_cards.posted.push(posted);
        let mut actions = vec![Action::tagged_alert(tag, AlertKind::Invitation, card)];
        if until.is_some() && uuid.is_none() {
            self.invitation_cards.finding.push(inviter, tag);
            actions.extend(self.find_uuid(inviter, now));
        }
        actions
    }

    pub(super) fn inviter_found(&mut self, announcement: &Announcement) -> Vec<Action> {
        let mut actions = Vec::new();
        for (tag, found) in self.invitation_cards.finding.collect(announcement) {
            let posted = &mut self.invitation_cards.posted;
            let Some(index) = posted.iter().position(|card| card.post.has_tag(tag)) else {
                continue;
            };
            match found {
                Ok(inviter) => {
                    posted[index].uuid = Some(inviter.uuid);
                    let card =
                        self.invitation_card(&self.invitation_cards.posted[index], Shown::Open);
                    let post = &mut self.invitation_cards.posted[index].post;
                    actions.extend(post.edit(card));
                }
                // The next lookup of the name can still find the player.
                Err(unknown) => self.invitation_cards.finding.push(&unknown.name, tag),
            }
        }
        actions
    }

    pub(super) fn invitation_posted(
        &mut self,
        tag: PostTag,
        message: Option<MessageRef>,
    ) -> Option<Action> {
        let posted = &mut self.invitation_cards.posted;
        let Some(message) = message else {
            posted.retain(|card| !card.post.has_tag(tag));
            return None;
        };
        let card = posted.iter_mut().find(|card| card.post.has_tag(tag))?;
        card.post.named(message)
    }

    pub(super) fn invitations_deleted(&mut self, messages: &[NonZeroU64]) {
        let posted = &mut self.invitation_cards.posted;
        posted.retain(|card| !card.post.is_one_of(messages));
    }

    pub(super) fn invitations_joined(&mut self, guild: &OutsideText) -> Vec<Action> {
        self.end_invitations(Shown::Joined, |card| card.invitation.guild == *guild)
    }

    pub(super) fn expire_invitations(&mut self, now: Instant) -> Vec<Action> {
        self.end_invitations(Shown::Expired, |card| {
            card.until.is_some_and(|until| now >= until)
        })
    }

    fn end_invitations(&mut self, shown: Shown, ends: impl Fn(&Posted) -> bool) -> Vec<Action> {
        let posted = &mut self.invitation_cards.posted;
        let ended: Vec<Posted> = posted.extract_if(.., |card| ends(card)).collect();
        let mut actions = Vec::new();
        for posted in ended {
            let card = self.invitation_card(&posted, shown);
            actions.extend(posted.post.end(card, &mut self.posts));
        }
        actions
    }
}
