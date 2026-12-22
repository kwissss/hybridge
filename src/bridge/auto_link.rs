use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::GREEN;
use super::commands::{self, Level};
use super::link_notice::channel_reply;
use super::lookups::{KeyState, Question};
use super::{
    Action, Card, Core, Link, MemberSearch, MessageRef, Part, PlayerUuid, Press, Requester,
    Response,
};

// Members set their Discord name on the profile at any time, so a profile without a match
// gets another look after this long.
const RECHECK: Duration = Duration::from_secs(24 * 3600);

// The reply in the channel names the member to everyone there, so it goes after this long.
const REPLY_TIME: Duration = Duration::from_secs(5 * 60);

// The message in the channel in place of a refused DM.
struct ChannelReply {
    link: Link,
    message: MessageRef,
    due: Instant,
}

#[derive(Default)]
pub struct AutoLinks {
    // By UUID, one player at a time, so a full member list never floods the APIs or holds up
    // lookups.
    queue: VecDeque<PlayerUuid>,
    // The UUID of the player under check, and once their profile is read, the Discord
    // username that the profile names.
    current: Option<(PlayerUuid, Option<String>)>,
    // By UUID.
    checked: HashMap<PlayerUuid, Instant>,
    // Auto-links that their members have not heard about yet.
    pub(super) notices: Vec<Link>,
    refusals: Vec<Refusal>,
    // The members whose DMs Discord refused since the start, who get their notices in the
    // channel.
    refused_dms: HashSet<NonZeroU64>,
    replies: Vec<ChannelReply>,
}

// A removed link, which auto-link does not make again while the player's profile names the
// same Discord username.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub uuid: PlayerUuid,
    pub member: NonZeroU64,
    // The name on the profile, which the first check after the unlink fills in.
    pub named: Option<String>,
}

// The Unlink button of the notices that version 0.1.3 and older posted, with the member of the link.
const NOTICE_UNLINK: &str = "unlink:";

pub(super) fn old_notice_button(id: &str) -> Option<&str> {
    id.strip_prefix(NOTICE_UNLINK)
}

impl AutoLinks {
    pub fn new(notices: Vec<Link>, refusals: Vec<Refusal>) -> Self {
        Self {
            notices,
            refusals,
            ..Self::default()
        }
    }

    pub(super) fn refusal(&mut self, uuid: PlayerUuid) -> Option<&mut Refusal> {
        self.refusals
            .iter_mut()
            .find(|refusal| refusal.uuid == uuid)
    }

    fn forget_refusal(&mut self, uuid: PlayerUuid) -> Action {
        self.refusals.retain(|refusal| refusal.uuid != uuid);
        Action::Save(Part::LinkRefusals(self.refusals.clone()))
    }

    pub(super) fn add_refusal(&mut self, refusal: Refusal) -> Action {
        self.refusals.retain(|other| other.uuid != refusal.uuid);
        self.refusals.push(refusal);
        Action::Save(Part::LinkRefusals(self.refusals.clone()))
    }
}

// Discord usernames are 2 to 32 of these characters. A profile can hold anything, such as an
// old name with #1234, which no member has now.
fn discord_username(named: &str) -> Option<String> {
    let name = named.trim().to_ascii_lowercase();
    let valid = (2..=32).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.');
    valid.then_some(name)
}

impl Core {
    // The member search needs the guild channel to find the Discord server.
    pub(super) fn auto_link_on(&self) -> bool {
        self.settings.auto_link()
            && self.settings.lookups()
            && self.settings.guild_channel().is_some()
    }

    // Players by UUID, in the order given.
    pub(super) fn auto_link_queue(
        &mut self,
        players: Vec<PlayerUuid>,
        now: Instant,
    ) -> Vec<Action> {
        if !self.auto_link_on() {
            return vec![];
        }
        for uuid in players {
            let auto = &self.auto_links;
            let recent =
                (auto.checked.get(&uuid)).is_some_and(|at| now.duration_since(*at) < RECHECK);
            let waiting = auto.queue.contains(&uuid)
                || auto
                    .current
                    .as_ref()
                    .is_some_and(|(current, _)| *current == uuid);
            // The bridge account's profile can name an admin, who is not that player.
            let skipped = self.link_of_uuid(uuid).is_some() || self.bridge_account.is(uuid);
            if !recent && !waiting && !skipped {
                self.auto_links.queue.push_back(uuid);
            }
        }
        if self.auto_links.current.is_some() {
            return vec![];
        }
        self.auto_link_next(now)
    }

    pub(super) fn auto_link_next(&mut self, now: Instant) -> Vec<Action> {
        self.auto_links.current = None;
        if !self.auto_link_on() {
            self.auto_links.queue.clear();
        }
        let Some(uuid) = self.auto_links.queue.pop_front() else {
            return vec![];
        };
        self.auto_links.current = Some((uuid, None));
        self.ask_hypixel(Question::DiscordName(uuid), now)
    }

    // Only the player under check waits for the Discord name on the profile.
    pub(super) fn auto_link_answered(
        &mut self,
        uuid: PlayerUuid,
        named: Result<Option<String>, String>,
        now: Instant,
    ) -> Vec<Action> {
        if self.auto_links.current != Some((uuid, None)) {
            return vec![];
        }
        match named {
            Ok(named) => self.auto_link_named(uuid, named, now),
            Err(_) => self.auto_link_failed(now),
        }
    }

    // With a refused key, each check would fail at Hypixel, so the rest waits for the next
    // member list, whose first check tries the key again.
    fn auto_link_failed(&mut self, now: Instant) -> Vec<Action> {
        if self.lookups.key == KeyState::Rejected {
            self.auto_links.queue.clear();
        }
        self.auto_link_next(now)
    }

    fn auto_link_named(
        &mut self,
        uuid: PlayerUuid,
        named: Option<String>,
        now: Instant,
    ) -> Vec<Action> {
        self.auto_links.checked.insert(uuid, now);
        if !self.auto_link_on() {
            return self.auto_link_next(now);
        }
        let username = named.as_deref().and_then(discord_username);
        let mut actions = Vec::new();
        if let Some(refusal) = self.auto_links.refusal(uuid)
            && let Some(refused) = &refusal.named
        {
            if Some(refused) == username.as_ref() {
                return self.auto_link_next(now);
            }
            actions.push(self.auto_links.forget_refusal(uuid));
        }
        let Some(username) = username else {
            actions.extend(self.auto_link_next(now));
            return actions;
        };
        self.auto_links.current = Some((uuid, Some(username.clone())));
        actions.push(Action::FindMember {
            channel: None,
            username,
        });
        actions
    }

    // A link made by hand in the meantime wins, and an auto-link never replaces a link.
    pub(super) fn member_found(
        &mut self,
        username: &str,
        search: MemberSearch,
        now: Instant,
    ) -> Vec<Action> {
        let Some((uuid, Some(searched))) = &self.auto_links.current else {
            return vec![];
        };
        if searched != username {
            return vec![];
        }
        let (uuid, searched) = (*uuid, searched.clone());
        // The next member list checks the player again, with the refusal as it was.
        let member = match search {
            MemberSearch::Failed => {
                self.auto_links.checked.remove(&uuid);
                return self.auto_link_next(now);
            }
            MemberSearch::Member(member) => Some(member),
            MemberSearch::NoMember => None,
        };
        let mut actions = Vec::new();
        // The first check after an unlink learns which name the refusal is about.
        if let Some(refusal) = self.auto_links.refusal(uuid) {
            if member == Some(refusal.member) {
                refusal.named = Some(searched);
                actions.push(Action::Save(Part::LinkRefusals(
                    self.auto_links.refusals.clone(),
                )));
                actions.extend(self.auto_link_next(now));
                return actions;
            }
            actions.push(self.auto_links.forget_refusal(uuid));
        }
        if let Some(member) = member
            && self.auto_link_on()
            && self.links.of_discord(member).is_none()
            && self.link_of_uuid(uuid).is_none()
        {
            let link = Link {
                discord: member,
                uuid,
            };
            self.links.set(link.clone());
            actions.push(self.save_links());
            actions.extend(self.sync_link(&link));
            let player = self.shown_name(&link.uuid);
            actions.push(Action::audit(Card::titled(
                "Auto-link",
                &format!(
                    "<@{member}> is linked to {player}, because {player}'s Hypixel profile names their Discord account."
                ),
                GREEN,
            )));
            self.auto_links
                .notices
                .retain(|notice| notice.discord != member);
            self.auto_links.notices.push(link);
            actions.push(Action::Save(Part::LinkNotices(
                self.auto_links.notices.clone(),
            )));
        }
        actions.extend(self.auto_link_next(now));
        actions
    }

    // The member hears about the auto-link when they next speak, so they see it then.
    // A link that changed since then needs no notice.
    pub(super) fn link_notice(
        &mut self,
        member: NonZeroU64,
        server: Option<NonZeroU64>,
        origin: MessageRef,
    ) -> Vec<Action> {
        let Some(at) = self
            .auto_links
            .notices
            .iter()
            .position(|link| link.discord == member)
        else {
            return vec![];
        };
        let link = self.auto_links.notices.remove(at);
        let mut actions = vec![Action::Save(Part::LinkNotices(
            self.auto_links.notices.clone(),
        ))];
        if self.links.of_discord(member) == Some(&link) {
            // A DM shows no server, so a link to the member's message says where it comes from.
            let below = server.map(|server| {
                format!(
                    "-# Sent because of your message in https://discord.com/channels/{server}/{}/{}",
                    origin.channel, origin.message
                )
            });
            actions.push(Action::LinkNotice {
                panel: self.private_notice(&link),
                in_channel: channel_reply(&link),
                link,
                below,
                dm: !self.auto_links.refused_dms.contains(&member),
                channel: origin.channel,
                message: Some(origin.message),
            });
        }
        actions
    }
}

impl Core {
    // A notice that reached no one waits for the member's next message again, unless the link
    // changed since.
    pub(super) fn link_notice_failed(
        &mut self,
        link: Link,
        refused: bool,
        reply: Option<MessageRef>,
        now: Instant,
    ) -> Vec<Action> {
        if refused {
            self.auto_links.refused_dms.insert(link.discord);
        }
        if let Some(message) = reply {
            self.auto_links.replies.push(ChannelReply {
                link,
                message,
                due: now + REPLY_TIME,
            });
            return vec![];
        }
        self.keep_notice(link).into_iter().collect()
    }

    fn keep_notice(&mut self, link: Link) -> Option<Action> {
        let notices = &mut self.auto_links.notices;
        if self.links.of_discord(link.discord) != Some(&link)
            || notices.iter().any(|notice| notice.discord == link.discord)
        {
            return None;
        }
        notices.push(link);
        Some(Action::Save(Part::LinkNotices(notices.clone())))
    }

    pub(super) fn expire_notice_replies(&mut self, now: Instant) -> Vec<Action> {
        let due = (self.auto_links.replies)
            .extract_if(.., |reply| now >= reply.due)
            .collect::<Vec<_>>();
        (due.iter())
            .filter_map(|reply| self.delete_reply(reply.message))
            .collect()
    }

    // The replies are not kept over a restart, so a stop deletes them, and their notices wait for
    // the members' next messages.
    pub(super) fn stopping_notice_replies(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        for ChannelReply { link, message, .. } in std::mem::take(&mut self.auto_links.replies) {
            actions.extend(self.delete_reply(message));
            actions.extend(self.keep_notice(link));
        }
        actions
    }

    pub(super) fn delete_reply(&self, message: MessageRef) -> Option<Action> {
        (self.access().can_edit_in(message.channel)).then_some(Action::DeleteMessage { message })
    }

    pub(super) fn notice_replies_deleted(&mut self, messages: &[NonZeroU64]) {
        (self.auto_links.replies).retain(|reply| !messages.contains(&reply.message.message));
    }

    // A removed link stays removed until the player's profile names another Discord account.
    pub(super) fn refuse_auto_link(&mut self, link: &Link) -> Action {
        self.auto_links.add_refusal(Refusal {
            uuid: link.uuid,
            member: link.discord,
            named: None,
        })
    }

    // An old notice in a channel is public, so only its member may use its button.
    pub(super) fn old_notice_pressed(
        &mut self,
        press: Press,
        member: &str,
        now: Instant,
    ) -> Vec<Action> {
        if member != press.user.to_string() {
            return vec![Action::Respond {
                interaction: press.interaction,
                response: Response::PrivateCard(commands::failure_card(
                    commands::link::UNLINK.title,
                    &format!(
                        "This button is for <@{member}>. Run /unlink to remove your own link."
                    ),
                )),
            }];
        }
        let requester = Requester::press(press.interaction);
        self.unlink(press.user, Level::Everyone, None, requester, now)
    }
}
