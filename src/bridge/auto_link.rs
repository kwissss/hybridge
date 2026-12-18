use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::{GREEN, escaped};
use super::commands::{self, Level};
use super::lookups::{KeyState, LinkCheck, Purpose};
use super::{
    Action, Block, ButtonPress, Card, Core, Link, MemberSearch, MessageRef, Panel, PanelButton,
    Part, Response, Style,
};

// Members set their Discord name on the profile at any time, so a profile without a match
// gets another look after this long.
const RECHECK: Duration = Duration::from_secs(24 * 3600);

#[derive(Default)]
pub struct AutoLinks {
    // One player at a time, so a full member list never floods the APIs or holds up lookups.
    queue: VecDeque<String>,
    // The player under check by name, and once their profile is read, their UUID and the
    // Discord username that the profile names.
    current: Option<(String, Option<(String, String)>)>,
    // By UUID.
    checked: HashMap<String, Instant>,
    // Auto-links that their members have not heard about yet.
    pub(super) notices: Vec<Link>,
    refusals: Vec<Refusal>,
}

// A removed link, which auto-link does not make again while the player's profile names the
// same Discord username.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub uuid: String,
    pub member: NonZeroU64,
    // The name on the profile, which the first check after the unlink fills in.
    pub named: Option<String>,
}

// The Unlink button of the notice about an auto-link, with the member of the link.
const NOTICE_UNLINK: &str = "unlink:";

pub(super) fn notice_button(id: &str) -> Option<&str> {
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

    pub(super) fn refusal(&mut self, uuid: &str) -> Option<&mut Refusal> {
        self.refusals
            .iter_mut()
            .find(|refusal| refusal.uuid == uuid)
    }

    fn forget_refusal(&mut self, uuid: &str) -> Action {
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

    // Each player by UUID once the player directory knows it, and by name, which the check
    // looks up.
    pub(super) fn auto_link_queue(
        &mut self,
        players: Vec<(Option<String>, String)>,
        now: Instant,
    ) -> Vec<Action> {
        if !self.auto_link_on() {
            return vec![];
        }
        // The bridge account's profile can name an admin, who is not that player.
        let unlinked: Vec<(String, bool)> = players
            .into_iter()
            .filter(|(uuid, _)| {
                uuid.as_deref().is_none_or(|uuid| {
                    self.link_of_uuid(uuid).is_none() && !self.bridge_account.is(uuid)
                })
            })
            .map(|(uuid, player)| {
                let recent = uuid
                    .and_then(|uuid| self.auto_links.checked.get(&uuid))
                    .is_some_and(|at| now.duration_since(*at) < RECHECK);
                (player, recent)
            })
            .collect();
        let auto = &mut self.auto_links;
        for (player, recent) in unlinked {
            let key = player.to_ascii_lowercase();
            let waiting = auto
                .queue
                .iter()
                .any(|queued| queued.eq_ignore_ascii_case(&key))
                || auto
                    .current
                    .as_ref()
                    .is_some_and(|(current, _)| current.eq_ignore_ascii_case(&key));
            if !recent && !waiting {
                auto.queue.push_back(player);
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
        let Some(player) = self.auto_links.queue.pop_front() else {
            return vec![];
        };
        self.auto_links.current = Some((player.clone(), None));
        self.look_up(player, None, Purpose::Link(LinkCheck::Auto), now)
    }

    // With a refused key, each check would fail at Hypixel, so the rest waits for the next
    // member list, whose first check tries the key again.
    pub(super) fn auto_link_failed(&mut self, now: Instant) -> Vec<Action> {
        if self.lookups.key == KeyState::Rejected {
            self.auto_links.queue.clear();
        }
        self.auto_link_next(now)
    }

    pub(super) fn auto_link_named(
        &mut self,
        player: String,
        uuid: String,
        named: Option<String>,
        now: Instant,
    ) -> Vec<Action> {
        self.auto_links.checked.insert(uuid.clone(), now);
        if !self.auto_link_on() {
            return self.auto_link_next(now);
        }
        let username = named.as_deref().and_then(discord_username);
        let mut actions = Vec::new();
        if let Some(refusal) = self.auto_links.refusal(&uuid)
            && let Some(refused) = &refusal.named
        {
            if Some(refused) == username.as_ref() {
                return self.auto_link_next(now);
            }
            actions.push(self.auto_links.forget_refusal(&uuid));
        }
        let Some(username) = username else {
            actions.extend(self.auto_link_next(now));
            return actions;
        };
        self.auto_links.current = Some((player, Some((uuid, username.clone()))));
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
        let Some((player, Some((uuid, searched)))) = &self.auto_links.current else {
            return vec![];
        };
        if searched != username {
            return vec![];
        }
        let (player, uuid, searched) = (player.clone(), uuid.clone(), searched.clone());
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
        if let Some(refusal) = self.auto_links.refusal(&uuid) {
            if member == Some(refusal.member) {
                refusal.named = Some(searched);
                actions.push(Action::Save(Part::LinkRefusals(
                    self.auto_links.refusals.clone(),
                )));
                actions.extend(self.auto_link_next(now));
                return actions;
            }
            actions.push(self.auto_links.forget_refusal(&uuid));
        }
        if let Some(member) = member
            && self.auto_link_on()
            && self.links.of_discord(member).is_none()
            && self.link_of_uuid(&uuid).is_none()
        {
            let link = Link {
                discord: member,
                uuid,
            };
            self.links.set(link.clone());
            actions.push(self.save_links());
            actions.extend(self.sync_link(&link));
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
            let player = escaped(self.link_name(&link));
            let text = format!(
                "### Link\nYou were linked to **{player}** automatically, because that player's Hypixel profile names your Discord account. If that is not you, press Unlink."
            );
            let unlink = PanelButton {
                id: format!("{NOTICE_UNLINK}{member}"),
                label: "Unlink".into(),
                style: Style::Danger,
            };
            // A DM shows no server, so a link to the member's message says where it comes from.
            let below = server.map(|server| {
                format!(
                    "-# Sent because of your message in https://discord.com/channels/{server}/{}/{}",
                    origin.channel, origin.message
                )
            });
            actions.push(Action::LinkNotice {
                link,
                panel: Panel {
                    color: GREEN,
                    blocks: vec![Block::Text(text), Block::Buttons(vec![unlink])],
                },
                below,
                channel: origin.channel,
                message: origin.message,
            });
        }
        actions
    }
}

impl Core {
    // The notice waits for the member's next message again, unless the link changed since.
    pub(super) fn link_notice_failed(&mut self, link: Link) -> Vec<Action> {
        let notices = &mut self.auto_links.notices;
        if self.links.of_discord(link.discord) != Some(&link)
            || notices.iter().any(|notice| notice.discord == link.discord)
        {
            return vec![];
        }
        notices.push(link);
        vec![Action::Save(Part::LinkNotices(notices.clone()))]
    }

    // A removed link stays removed until the player's profile names another Discord account.
    pub(super) fn refuse_auto_link(&mut self, link: &Link) -> Action {
        self.auto_links.add_refusal(Refusal {
            uuid: link.uuid.clone(),
            member: link.discord,
            named: None,
        })
    }

    // The auto-link notice is public, so only its member may use its button.
    pub(super) fn notice_unlink_pressed(
        &mut self,
        press: ButtonPress,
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
        self.unlink(press.user, Level::Everyone, None, press.interaction, now)
    }
}
