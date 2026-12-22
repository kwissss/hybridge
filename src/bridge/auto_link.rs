use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::GREEN;
use super::commands::{self, Level};
use super::link_notice::{ChannelReply, channel_reply};
use super::lookups::{KeyState, Question};
use super::{
    Action, Card, Core, Link, MemberSearch, MessageRef, Part, PlayerUuid, Press, Requester,
    Response,
};

// Members set their Discord name on the profile at any time, so a profile without a match
// gets another look after this long.
const RECHECK: Duration = Duration::from_secs(24 * 3600);

// Members open their DMs at any time, and Discord does not tell the bot, so a member whose DM
// Discord refused gets another try after this long.
const DM_RETRY: Duration = Duration::from_secs(24 * 3600);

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
    // When Discord last refused a DM to each member.
    pub(super) refused_dms: HashMap<NonZeroU64, Instant>,
    pub(super) replies: Vec<ChannelReply>,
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

    pub(super) fn searching(&self, username: &str) -> bool {
        matches!(&self.current, Some((_, Some(searched))) if searched == username)
    }

    // The search was on a server that is no longer the bridge's, so the next member list checks the
    // player again.
    pub(super) fn forget_search(&mut self) {
        if let Some((uuid, _)) = self.current.take_if(|(_, searched)| searched.is_some()) {
            self.checked.remove(&uuid);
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
pub(super) fn discord_username(named: &str) -> Option<String> {
    let name = named.trim().to_ascii_lowercase();
    let valid = (2..=32).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.');
    valid.then_some(name)
}

impl Core {
    // The member search needs the bridge's server, and a guild channel names it once Discord lists
    // the channels. Without either, each profile read would be for nothing.
    pub(super) fn auto_link_on(&self) -> bool {
        self.settings.auto_link()
            && self.settings.lookups()
            && (self.bridge_server().is_some() || self.settings.guild_channel().is_some())
            && !self.server_left()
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
        // The next member list after auto-link is on again checks the player.
        if !self.auto_link_on() {
            return self.auto_link_next(now);
        }
        self.auto_links.checked.insert(uuid, now);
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
        // The answer to a search of Link members for the same name counts here too.
        if !self.member_searches.searching(&username) {
            actions.push(Action::FindMember {
                server: None,
                username,
            });
        }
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
        // An answer from before the removal says nothing about the members after the return.
        let search = match self.server_left() {
            true => MemberSearch::Failed,
            false => search,
        };
        // After a failed search, the next member list checks the player again, with the refusal as
        // it was.
        let member = match search {
            MemberSearch::Member(member) => Some(member.discord),
            MemberSearch::NoMember => None,
            MemberSearch::Failed => {
                self.auto_links.checked.remove(&uuid);
                return self.auto_link_next(now);
            }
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
        now: Instant,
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
            let refused = (self.auto_links.refused_dms.get(&member))
                .is_some_and(|at| now.duration_since(*at) < DM_RETRY);
            actions.push(Action::LinkNotice {
                panel: self.private_notice(&link),
                channel_panel: channel_reply(&link),
                link,
                below,
                dm: !refused,
                channel: origin.channel,
                message: Some(origin.message),
            });
        }
        actions
    }
}

impl Core {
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
