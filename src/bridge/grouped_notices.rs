use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::action_contents::Place;
use super::cards::unix;
use super::head_emojis::{HEAD_GAP, Ready};
use super::login_notices::login_text;
use super::marks::Mark;
use super::posts::Owner;
use super::{Action, Card, Core, MessageRef, PlayerUuid, Post, PostTag};

// Discord limits the edits of a message older than an hour (error 30046).
const EDITABLE: Duration = Duration::from_secs(3600);
const MOST_MEMBERS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Who {
    Finding,
    Player(PlayerUuid),
    // Mojang cannot name the player.
    Unknown,
}

// A login notice as a line of a group.
pub(super) struct GroupLine {
    // The number of its guild notification, for the answer to the lookup of its player.
    number: u64,
    who: Who,
    time: u64,
    // The head emoji, or the blank mark in its place.
    head: String,
    text: String,
}

impl GroupLine {
    pub(super) fn new(number: u64, who: Who, player: &str, text: &str, at: SystemTime) -> Self {
        Self {
            number,
            who,
            time: unix(at),
            head: String::new(),
            text: login_text(player, text),
        }
    }

    fn uuid(&self) -> Option<PlayerUuid> {
        match self.who {
            Who::Player(uuid) => Some(uuid),
            Who::Finding | Who::Unknown => None,
        }
    }

    fn shown(&self) -> String {
        let gap = if self.head.is_empty() { "" } else { HEAD_GAP };
        let Self {
            time, head, text, ..
        } = self;
        format!("-# <t:{time}:t>{HEAD_GAP}{head}{gap}{text}")
    }
}

struct Group {
    channel: NonZeroU64,
    tag: PostTag,
    started: Instant,
    // None until Discord names the post's message.
    message: Option<NonZeroU64>,
    // The lines changed before Discord named the message, so it gets an edit then.
    changed: bool,
    // The post passed the outbox, so a post that passes later comes after it.
    left: bool,
    // The newest message that came to the channel before Discord named the group's.
    newest: Option<NonZeroU64>,
    // It takes no new notice, but the heads and players of its lines can still come.
    ended: bool,
    lines: Vec<GroupLine>,
}

impl Group {
    fn card(&self) -> Card {
        let lines: Vec<String> = self.lines.iter().map(GroupLine::shown).collect();
        Card {
            color: None,
            head: None,
            waits: None,
            sections: vec![lines.join("\n")],
            buttons: Vec::new(),
            footnote: None,
            spaced: false,
        }
    }

    fn edit(&mut self) -> Option<Action> {
        let Some(message) = self.message else {
            self.changed = true;
            return None;
        };
        Some(Action::EditMessage {
            message: MessageRef {
                channel: self.channel,
                message,
            },
            card: self.card(),
            enabled: true,
        })
    }

    fn editable(&self, now: Instant) -> bool {
        now.duration_since(self.started) < EDITABLE
    }
}

// The groups of login notices, the newest last. Only the newest can take a new notice.
#[derive(Default)]
pub(super) struct GroupedNotices {
    groups: Vec<Group>,
}

impl Core {
    pub(super) fn grouped_notice(
        &mut self,
        channel: NonZeroU64,
        mut line: GroupLine,
        now: Instant,
    ) -> Vec<Action> {
        self.forget_finished_groups(now);
        let mut actions = Vec::new();
        line.head = self
            .group_head(line.who, now, &mut actions)
            .unwrap_or_else(|| self.mark(Mark::Blank));
        let groups = &mut self.grouped_notices.groups;
        if let Some(group) = groups.last_mut()
            && !group.ended
            && group.channel == channel
        {
            if let Some(uuid) = line.uuid() {
                group.lines.retain(|other| other.uuid() != Some(uuid));
            }
            if group.lines.len() < MOST_MEMBERS {
                group.lines.push(line);
                actions.extend(group.edit());
                return actions;
            }
        }
        for group in groups.iter_mut() {
            group.ended = true;
        }
        let mut group = Group {
            channel,
            tag: PostTag::default(),
            started: now,
            message: None,
            changed: false,
            left: false,
            newest: None,
            ended: false,
            lines: vec![line],
        };
        let post = Post::Card {
            channel,
            card: group.card(),
        };
        let (tag, post) = self.posts.post(Owner::GroupedNotices, post);
        group.tag = tag;
        groups.push(group);
        actions.push(post);
        actions
    }

    // The lookup of a line that went into its group with the blank mark.
    pub(super) fn grouped_player_found(
        &mut self,
        number: u64,
        player: Option<PlayerUuid>,
        now: Instant,
    ) -> Vec<Action> {
        let groups = &mut self.grouped_notices.groups;
        groups.retain(|group| group.editable(now));
        let line = groups
            .iter_mut()
            .flat_map(|group| &mut group.lines)
            .find(|line| line.number == number);
        let Some(line) = line else {
            return vec![];
        };
        let Some(uuid) = player else {
            line.who = Who::Unknown;
            return vec![];
        };
        line.who = Who::Player(uuid);
        let mut actions = Vec::new();
        let head = self.group_head(Who::Player(uuid), now, &mut actions);
        for group in &mut self.grouped_notices.groups {
            let Some(line) = group.lines.iter_mut().find(|line| line.number == number) else {
                continue;
            };
            if let Some(head) = &head {
                line.head.clone_from(head);
            }
            let newest = group
                .lines
                .iter()
                .rfind(|line| line.uuid() == Some(uuid))
                .map(|line| line.number);
            let before = group.lines.len();
            group
                .lines
                .retain(|line| line.uuid() != Some(uuid) || Some(line.number) == newest);
            if head.is_some() || group.lines.len() < before {
                actions.extend(group.edit());
            }
        }
        actions
    }

    // The upload of a head answered. After a failed one, a line keeps what it shows.
    pub(super) fn fill_grouped_heads(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let groups = &mut self.grouped_notices.groups;
        groups.retain(|group| group.editable(now));
        if !groups
            .iter()
            .any(|group| group.lines.iter().any(|line| line.uuid() == Some(uuid)))
        {
            return vec![];
        }
        let mut actions = Vec::new();
        let Some(head) = self.group_head(Who::Player(uuid), now, &mut actions) else {
            return actions;
        };
        for group in &mut self.grouped_notices.groups {
            let line = group
                .lines
                .iter_mut()
                .find(|line| line.uuid() == Some(uuid) && line.head != head);
            if let Some(line) = line {
                line.head.clone_from(&head);
                actions.extend(group.edit());
            }
        }
        actions
    }

    pub(super) fn grouped_notices_posted(
        &mut self,
        tag: PostTag,
        message: Option<MessageRef>,
    ) -> Vec<Action> {
        let groups = &mut self.grouped_notices.groups;
        let Some(at) = groups.iter().position(|group| group.tag == tag) else {
            return vec![];
        };
        let Some(message) = message else {
            groups.remove(at);
            return vec![];
        };
        let group = &mut groups[at];
        group.message = Some(message.message);
        // Discord gives a later message a higher ID.
        group.ended |= group.newest.is_some_and(|newest| newest > message.message);
        if !std::mem::take(&mut group.changed) {
            return vec![];
        }
        group.edit().into_iter().collect()
    }

    // A message in any channel, also the bridge's own, which can come before or after Discord
    // names the group's message.
    pub(super) fn end_groups_before(&mut self, came: MessageRef) {
        for group in &mut self.grouped_notices.groups {
            if group.channel != came.channel {
                continue;
            }
            match group.message {
                Some(message) => group.ended |= came.message > message,
                None => group.newest = group.newest.max(Some(came.message)),
            }
        }
    }

    // A post of the bridge ends the group before Discord sends the message back, so a notice
    // right after it does not go above it.
    pub(super) fn end_groups_before_posts(&mut self, leaving: &[Action]) {
        let groups = &mut self.grouped_notices.groups;
        for action in leaving {
            if let Action::Post { tag, .. } = action
                && let Some(group) = groups.iter_mut().find(|group| group.tag == *tag)
            {
                group.left = true;
                continue;
            }
            let Some(Place::Channel(channel)) = action.place() else {
                continue;
            };
            for group in groups.iter_mut() {
                group.ended |= group.left && group.channel == channel;
            }
        }
    }

    // While the gateway is down, after a connection that Discord did not resume, and while the bot
    // is not on the server, the bridge misses messages, so it cannot tell whether a group is still
    // the newest.
    pub(super) fn end_groups(&mut self) {
        for group in &mut self.grouped_notices.groups {
            group.ended = true;
        }
    }

    // Discord sends no message of a channel that the bot cannot view. Only the newest group can
    // still take a notice.
    pub(super) fn end_group_without_access(&mut self) {
        let newest = self.grouped_notices.groups.last();
        if newest.is_some_and(|group| !self.access().can_post(group.channel)) {
            self.end_groups();
        }
    }

    pub(super) fn grouped_notices_deleted(&mut self, messages: &[NonZeroU64]) {
        self.grouped_notices.groups.retain(|group| {
            group
                .message
                .is_none_or(|message| !messages.contains(&message))
        });
    }

    fn group_head(&mut self, who: Who, now: Instant, out: &mut Vec<Action>) -> Option<String> {
        let Who::Player(uuid) = who else {
            return None;
        };
        match self.head_emoji(uuid, now, out) {
            Ready::Head(head) => Some(head),
            Ready::Waiting | Ready::Without => None,
        }
    }

    // An ended group stays while its message, a player, or a head can still come.
    fn forget_finished_groups(&mut self, now: Instant) {
        let listed = self.head_emojis.listed.as_ref();
        let uploading =
            |uuid: PlayerUuid| listed.is_some_and(|listed| listed.uploading.contains(&uuid));
        self.grouped_notices.groups.retain(|group| {
            let waits = |line: &GroupLine| match line.who {
                Who::Finding => true,
                Who::Player(uuid) => uploading(uuid),
                Who::Unknown => false,
            };
            group.editable(now)
                && (!group.ended || group.message.is_none() || group.lines.iter().any(waits))
        });
    }
}
