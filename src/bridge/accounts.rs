use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Instant;

use super::asking::Asking;
use super::cards::{GREEN, YELLOW};
use super::commands::{self, Level};
use super::directory::{INVALID_NAME, Player, Unknown, Waiting};
use super::head_places::head_place;
use super::link_codes::LinkCode;
use super::link_message::link_button;
use super::mentions::mention;
use super::profile_links::ProfileLink;
use super::shown_name::ShownName;
use super::{Action, Button, Card, CommandAnswer, Core, Part, PlayerLog, PlayerUuid, Requester};

// A Discord member paired with a Minecraft account.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub discord: NonZeroU64,
    pub uuid: PlayerUuid,
}

#[derive(Default)]
pub struct Links {
    links: Vec<Link>,
    // A code waits for !link in guild chat.
    pub(super) codes: HashMap<String, LinkCode>,
    pub(super) finding: Waiting<LinkFinding>,
    // With the name as Mojang writes it.
    pub(super) asking: Asking<(ProfileLink, String)>,
    // When a failed /link last asked for a profile again, by the player.
    pub(super) asked_again: HashMap<PlayerUuid, Instant>,
}

pub(super) enum LinkFinding {
    // A /forcelink.
    Force {
        admin: NonZeroU64,
        member: NonZeroU64,
        requester: Requester,
    },
    // An unlink by player name.
    Unlink(Requester),
    Profile(ProfileLink),
}

// The buttons under the link hint, which anyone in the channel can press.
pub(super) const LINK_CODE_BUTTON: &str = "link-code";
pub(super) const UNLINK_BUTTON: &str = "unlink";

impl Links {
    pub fn new(links: Vec<Link>) -> Self {
        Self {
            links,
            codes: HashMap::new(),
            finding: Waiting::default(),
            asking: Asking::default(),
            asked_again: HashMap::new(),
        }
    }

    pub fn all(&self) -> &[Link] {
        &self.links
    }

    pub fn of_discord(&self, discord: NonZeroU64) -> Option<&Link> {
        self.links.iter().find(|link| link.discord == discord)
    }

    // One Discord member has one Minecraft account, and the other way round.
    // The links it replaces, the member's own link to another player too.
    fn set(&mut self, link: Link) -> Vec<Link> {
        let (kept, replaced) = std::mem::take(&mut self.links)
            .into_iter()
            .partition(|other| other.discord != link.discord && other.uuid != link.uuid);
        self.links = kept;
        self.links.push(link.clone());
        replaced.into_iter().filter(|old| *old != link).collect()
    }
}

impl Core {
    // A player whom the player directory does not know has no link that the bridge can find.
    pub(super) fn link_of_player(&self, player: &str) -> Option<&Link> {
        self.link_of_uuid(self.uuid_of(player)?)
    }

    pub(super) fn link_of_uuid(&self, uuid: PlayerUuid) -> Option<&Link> {
        self.links.links.iter().find(|link| link.uuid == uuid)
    }

    pub(super) fn link_name(&self, link: &Link) -> ShownName {
        self.shown_name(&link.uuid)
    }

    pub(super) fn player_of_link(&self, link: &Link) -> Player {
        Player {
            uuid: link.uuid,
            name: self.link_name(link),
        }
    }

    // The buttons act for whoever presses them, so each member changes only their own link.
    pub(super) fn link_hint(&self, member: NonZeroU64) -> Card {
        let Some(link) = self.links.of_discord(member) else {
            return self.link_my_account();
        };
        let text = format!(
            "You are already linked to {}**{}**.",
            head_place(Some(link.uuid)),
            self.link_name(link)
        );
        let another =
            "-# If you want to use another account, you don't have to unlink this one first.";
        let button = |id: &str, label, danger| Button {
            id: id.into(),
            label,
            danger,
            emoji: None,
            disabled: false,
        };
        let buttons = vec![
            button(LINK_CODE_BUTTON, "Link another account", false),
            button(UNLINK_BUTTON, "Unlink", true),
        ];
        Card {
            undivided_buttons: true,
            ..Card::new(GREEN, None, vec![text, another.into()], buttons)
        }
    }

    fn link_my_account(&self) -> Card {
        let why = "**Your Discord account isn't linked to a Minecraft account yet.**";
        let mut how = "To link it, press Link my account.".to_string();
        // Without a key, the button gives a code.
        if self.settings.lookups() {
            how.push_str(" Then enter your Minecraft name.");
        }
        Card {
            undivided_buttons: true,
            ..Card::new(YELLOW, None, vec![why.into(), how], vec![link_button()])
        }
    }

    // The text before the way to link is Discord text.
    pub(super) fn how_to_link(&self, first: &str) -> Card {
        let text = format!(
            "{first}To link, run /link here, then type `{}link <code>` in guild chat.{}",
            self.settings.command_prefix(),
            self.outside_guild_way()
        );
        let button = Button {
            id: LINK_CODE_BUTTON.into(),
            label: "Get a link code",
            danger: false,
            emoji: None,
            disabled: false,
        };
        Card {
            buttons: vec![button],
            ..Card::titled(commands::link::LINK.title, &text, YELLOW)
        }
    }

    // A player outside the guild cannot use guild chat, but the Hypixel profile needs the
    // key that reads them.
    pub(super) fn outside_guild_way(&self) -> &'static str {
        if self.settings.reads_outside_guild() {
            " Not in the guild? Run /link with your Minecraft name. It checks your Hypixel profile for your Discord name."
        } else {
            ""
        }
    }

    // An admin vouches for the pair, so the link replaces whatever links either side had.
    pub(super) fn force_link(
        &mut self,
        admin: NonZeroU64,
        member: NonZeroU64,
        player: String,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        if !commands::valid_player_name(&player) {
            let card = self.refusal(INVALID_NAME);
            return self.answer(requester, CommandAnswer::on_discord(card).private());
        }
        let (wait, requester) = requester.waits(true);
        let mut actions: Vec<Action> = wait.into_iter().collect();
        let finding = LinkFinding::Force {
            admin,
            member,
            requester,
        };
        self.links.finding.push(&player, finding);
        actions.extend(self.find_uuid(&player, now));
        actions
    }

    // The player is the name as the player directory knows it.
    pub(super) fn force_link_found(
        &mut self,
        admin: NonZeroU64,
        member: NonZeroU64,
        requester: Requester,
        found: Result<Player, Unknown>,
    ) -> Vec<Action> {
        let title = commands::force_link::FORCELINK.title;
        let Player { uuid, name: player } = match found {
            Ok(player) => player,
            Err(unknown) => {
                let card = self.refusal(&unknown.text().to_string());
                return self.answer(requester, CommandAnswer::on_discord(card).private());
            }
        };
        let link = Link {
            discord: member,
            uuid,
        };
        let (linked, replaced) = self.make_link(link);
        let mut text = format!("<@{member}> is linked to {player}.");
        let (own, others): (Vec<&Link>, Vec<&Link>) =
            replaced.iter().partition(|old| old.discord == member);
        for old in own {
            text.push_str(&format!(
                " It replaces their link to {}.",
                self.link_name(old)
            ));
        }
        for old in others {
            text.push_str(&format!(
                " It replaces the link of <@{}> to {}.",
                old.discord,
                self.link_name(old)
            ));
        }
        let answer = CommandAnswer::on_discord(Card::titled(title, &text, GREEN)).private();
        let mut actions = self.answer(requester, answer);
        actions.extend(linked);
        actions.push(Action::audit(commands::audit_entry(
            title,
            admin,
            &format!("/forcelink <@{member}> {player}"),
            &text,
            GREEN,
        )));
        actions
    }

    // An admin can remove anyone's link; a member only their own.
    pub(super) fn unlink(
        &mut self,
        member: NonZeroU64,
        level: Level,
        player: Option<String>,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        let link = match player {
            Some(_) if level < Level::Admin => {
                let card = self.refusal("Only admins can unlink another member.");
                return self.answer(requester, CommandAnswer::on_discord(card).private());
            }
            Some(player) if let Some(mentioned) = mention(&player) => {
                let Some(link) = self.links.of_discord(mentioned) else {
                    return self.refuse_unlinked(mentioned, requester);
                };
                Some(link.clone())
            }
            Some(player) => {
                let (wait, requester) = requester.waits(true);
                self.links
                    .finding
                    .push(&player, LinkFinding::Unlink(requester));
                let mut actions: Vec<Action> = wait.into_iter().collect();
                actions.extend(self.find_uuid(&player, now));
                return actions;
            }
            None => self.links.of_discord(member).cloned(),
        };
        let Some(link) = link else {
            let card = self.refusal("There is no such link.");
            return self.answer(requester, CommandAnswer::on_discord(card).private());
        };
        let removed = CommandAnswer::on_discord(self.removed_card(&link)).private();
        let mut actions = self.answer(requester, removed);
        actions.extend(self.remove_link(&link));
        actions
    }

    // Gives back the links that the new one replaces, too.
    pub(super) fn make_link(&mut self, link: Link) -> (Vec<Action>, Vec<Link>) {
        let unchanged = self.links.all().contains(&link);
        let replaced = self.links.set(link.clone());
        let mut ended = Vec::new();
        for old in &replaced {
            ended.extend(if old.discord == link.discord {
                self.join_roles_leave(old)
            } else {
                self.unsync(old)
            });
        }
        self.linked_during_mute(&link);
        let mut actions = Vec::from_iter(self.linked_during_ban(&link));
        actions.extend(self.with_links_saved(ended));
        actions.extend(self.sync_link(&link));
        actions.extend(replaced.iter().map(|old| self.link_removed(old)));
        actions.extend(self.forget_join_name(link.uuid));
        if !unchanged {
            actions.push(Action::LogPlayer(PlayerLog::Linked {
                discord: link.discord,
                player: self.named_player(link.uuid),
            }));
        }
        (actions, replaced)
    }

    pub(super) fn remove_link(&mut self, link: &Link) -> Vec<Action> {
        self.links.links.retain(|other| other != link);
        let ended = self.unsync(link);
        let mut actions = self.with_links_saved(ended);
        actions.push(self.link_removed(link));
        actions
    }

    fn link_removed(&self, link: &Link) -> Action {
        Action::LogPlayer(PlayerLog::Unlinked {
            discord: link.discord,
            player: self.named_player(link.uuid),
        })
    }

    // The leaving roles are saved first, then the given join roles, then the links. After a crash
    // before the last save, the old link still has the leaving roles, and the next sync takes them
    // or gives them again. With the links first, no sync would cover a member whose link
    // is gone, and the next member who links the old player would get no join role.
    fn with_links_saved(&self, ended: Vec<Action>) -> Vec<Action> {
        let (mut actions, rest): (Vec<Action>, Vec<Action>) =
            (ended.into_iter()).partition(|action| {
                matches!(
                    action,
                    Action::Save(Part::WaitingRoleRemovals(_) | Part::GivenJoinRoles(_))
                )
            });
        actions.push(self.save_links());
        actions.extend(rest);
        actions
    }

    // The player is the name as the player directory knows it.
    pub(super) fn unlink_found(
        &mut self,
        requester: Requester,
        found: Result<Player, Unknown>,
    ) -> Vec<Action> {
        let link = found
            .as_ref()
            .ok()
            .and_then(|player| self.link_of_uuid(player.uuid))
            .cloned();
        let player = match &found {
            Ok(player) => player.name.plain().to_string(),
            Err(unknown) => unknown.name.clone(),
        };
        let Some(link) = link else {
            let text = found.err().map_or_else(
                || "There is no such link.".into(),
                |unknown| unknown.text().to_string(),
            );
            let card = self.refusal(&text);
            let line = format!("{player} is not linked to Discord.");
            return self.answer(requester, CommandAnswer::new(line, card));
        };
        let line = format!("{player} is no longer linked to Discord.");
        let answer = CommandAnswer::new(line, self.removed_card(&link));
        let mut actions = self.answer(requester, answer);
        actions.extend(self.remove_link(&link));
        actions
    }

    pub(super) fn removed_card(&self, link: &Link) -> Card {
        let text = format!("The link to {} is removed.", self.link_name(link));
        Card::titled(commands::unlink::UNLINK.title, &text, GREEN)
    }

    fn save_links(&self) -> Action {
        Action::Save(Part::Links(self.links.links.clone()))
    }
}
