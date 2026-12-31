use std::num::NonZeroU64;
use std::time::Instant;

use super::Press;
use super::link_message::LinkMessage;
use super::member_searches::MemberSearches;
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, Style, button};
use super::setting::{KEYS, Key};
use super::waitlist::Waitlist;
use super::{Action, Core, Event, Part};
use crate::config::Source;

const MOVE_QUESTION: &str = "Move the bridge to another server?\n\
    This clears its channels, roles, and role permissions. Then use /config in the other server.";

impl Core {
    // A guild channel from a variable keeps the bridge on that channel's server.
    fn can_move(&self) -> bool {
        self.discord_access.pinned.is_some() && self.settings.locked(Key::GuildChannel).is_none()
    }

    // Move to another server on the Bridge page, or the question that it asks.
    pub(super) fn move_blocks(&self, panel: NonZeroU64) -> Vec<Block> {
        if !self.can_move() {
            return vec![];
        }
        if self.panels.asks(panel) == Some(&Control::Move) {
            return vec![
                Block::Text(MOVE_QUESTION.into()),
                Block::Buttons(vec![
                    button(panel, Control::ConfirmMove, "Move", Style::Danger),
                    button(panel, Control::CancelMove, "Cancel", Style::Secondary),
                ]),
            ];
        }
        vec![Block::Section {
            text: "**Move to another server**\nLets the bridge start over in another server."
                .into(),
            button: button(panel, Control::Move, "Move", Style::Danger),
        }]
    }

    // The panel closes, because the next /config in any server opens a new one there. None
    // without a pinned server.
    pub(super) fn move_server(
        &mut self,
        panel: NonZeroU64,
        by: &Press,
        now: Instant,
    ) -> Option<Vec<Action>> {
        if !self.can_move() {
            return None;
        }
        let what = "Discord server".to_string();
        let mut actions = self.change_kept(panel, by, now, what, Area::BridgeTopic, |core| {
            let server = core.discord_access.pinned.take()?;
            Some((server.to_string(), "none".into(), Part::BridgeServer(None)))
        });
        if actions.is_empty() {
            return None;
        }
        let log = self.access().log_channel();
        for action in &mut actions {
            if let Action::Audit { channel, .. } = action {
                *channel = log;
            }
        }
        actions.insert(0, self.close_panel(panel, by.interaction.clone()));
        actions.extend(self.forget_server(true, now));
        Some(actions)
    }

    // Whether this answer is about the members of a server that is not the bridge's. The bridge
    // has no server after a move until the next /config, and after the deletion of the guild
    // channel that named it.
    pub(super) fn answers_for_old_server(&self, event: &Event) -> bool {
        match event {
            // A move forgets the searches, so an answer that a feature still waits for while the
            // bridge has no server is no answer from before the move.
            Event::MemberFound { server, .. } | Event::MembersSearched { server, .. } => {
                server.is_some_and(|server| self.is_other_server(server))
            }
            Event::Nicknames { server, .. }
            | Event::ServerMembers { server, .. }
            | Event::MemberSynced { server, .. } => {
                server.is_some() && *server != self.bridge_server()
            }
            _ => false,
        }
    }

    // A role sync on the old server changes no record, but its job is done.
    pub(super) fn old_server_answered(&mut self, event: Event) -> Vec<Action> {
        let Event::MemberSynced {
            member,
            in_run,
            outcome,
            ..
        } = event
        else {
            return vec![];
        };
        // Otherwise the queue takes the member's next answer for this one.
        self.role_queue.answered(member);
        // A move ends the run, so a run that is there while the bridge has no server waits for
        // this answer.
        if in_run && self.bridge_server().is_none() {
            return self.member_synced(member, &outcome);
        }
        vec![]
    }

    // The channels and roles of the old server mean nothing on the next one, so the next
    // /config starts them over. A variable's setting stays, and only its stored value goes.
    pub(super) fn forget_server(&mut self, on_server: bool, now: Instant) -> Vec<Action> {
        let keys: Vec<_> = KEYS.into_iter().filter(|key| key.server_bound()).collect();
        for &key in &keys {
            if self.settings.locked(key).is_none() {
                self.settings.set(key, key.default_value());
                self.settings.set_source(key, Source::Default);
            }
        }
        let mut actions = vec![Action::ForgetSettings(
            keys.iter().map(|key| key.name()).collect(),
        )];
        actions.extend(self.recommended_reset(&keys));
        actions.extend(self.permissions.forget().map(Action::Save));
        actions.extend(self.forget_server_roles());
        self.member_searches = MemberSearches::default();
        self.join_links.forget_searches();
        actions.extend(self.forget_standing::<Waitlist>(on_server, now));
        actions.extend(self.forget_standing::<LinkMessage>(on_server, now));
        actions.extend(self.competitions_moved(on_server));
        actions.extend(self.close_all_panels());
        actions
    }
}
