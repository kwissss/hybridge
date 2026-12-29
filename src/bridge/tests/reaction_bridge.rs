use super::player_links::{directory_knows, id};
use super::*;

// The post of the player's line that the members of the tests react to.
pub(super) const POST: u64 = 900;

// The wait of a reaction line starts with its first reaction and lasts this long.
pub(super) const WAIT: u64 = 3000;

// A settled bridge that knows Steve, with the times of its events in milliseconds.
pub(super) struct Bridge {
    pub(super) core: Core,
    start: Instant,
}

// The player directory knows Steve and Alex.
pub(super) fn steve_known() -> Kept {
    Kept {
        player_names: directory_knows(&["Steve", "Alex"]),
        ..Kept::default()
    }
}

pub(super) fn chat_text(chat: Chat) -> &'static str {
    match chat {
        Chat::Guild => "Guild",
        Chat::Officer => "Officer",
    }
}

pub(super) fn channel_of(chat: Chat) -> NonZeroU64 {
    match chat {
        Chat::Guild => GUILD_CHANNEL,
        Chat::Officer => OFFICER_CHANNEL,
    }
}

// Member 7 is Loaf, and each other member is named by their ID.
pub(super) fn reaction(member: u64, emoji: &str, post: u64) -> Reaction {
    let name = match member {
        7 => "Loaf".to_string(),
        _ => format!("Member {member}"),
    };
    Reaction {
        channel: GUILD_CHANNEL,
        message: id(post),
        user: id(member),
        author: user(&name),
        emoji: ReactedEmoji::Unicode(emoji.into()),
    }
}

impl Bridge {
    pub(super) fn new(start: impl Start) -> Self {
        let (core, start) = settled_core_with(start);
        Self { core, start }
    }

    // Steve wrote "hi" in guild chat at 0 ms, and Discord named its post.
    pub(super) fn with_line() -> Self {
        let mut bridge = Self::new(steve_known());
        bridge.steve_says(0, Chat::Guild, POST);
        bridge
    }

    pub(super) fn at(&self, ms: u64) -> Instant {
        self.start + Duration::from_millis(ms)
    }

    // Hypixel shows each chat line of the actions back at once.
    pub(super) fn shown_back(&mut self, ms: u64, actions: Vec<Action>) -> Vec<Action> {
        let at = self.at(ms);
        shown_back(&mut self.core, actions, at)
    }

    // An admin uses a control of an open panel.
    pub(super) fn admin(&mut self, ms: u64, control: &str, values: &[&str]) -> Vec<Action> {
        let at = self.at(ms);
        super::panel::open(&mut self.core, at);
        self.handle(ms, super::panel::panel_press(control, values, "b1"))
    }

    pub(super) fn handle(&mut self, ms: u64, event: Event) -> Vec<Action> {
        let at = self.at(ms);
        self.core.handle(event, at)
    }

    pub(super) fn steve_says(&mut self, ms: u64, chat: Chat, post: u64) {
        let said = self.handle(ms, line(&format!("{} > Steve: hi", chat_text(chat))));
        self.named(ms, &said, chat, post);
    }

    pub(super) fn named(&mut self, ms: u64, posts: &[Action], chat: Chat, post: u64) {
        let message = MessageRef {
            channel: channel_of(chat),
            message: id(post),
        };
        self.handle(ms, posted(posts, Some(message)));
    }

    pub(super) fn reacts(&mut self, ms: u64, reaction: Reaction) -> Vec<Action> {
        self.handle(ms, Event::Reacted(Box::new(reaction)))
    }

    // Member `member` reacts with a flame to the post of Steve's line.
    pub(super) fn fire(&mut self, ms: u64, member: u64) -> Vec<Action> {
        self.reacts(ms, reaction(member, "🔥", POST))
    }

    // What the game gets from a tick every 100 ms between the two times, where Hypixel shows each
    // chat line back at once.
    pub(super) fn sends(&mut self, from: u64, to: u64) -> Vec<Action> {
        let mut sent = Vec::new();
        for ms in (from..=to).step_by(100) {
            let ticked = self.handle(ms, Event::Tick);
            sent.extend(sends(self.shown_back(ms, ticked)));
        }
        sent
    }
}

pub(super) fn seen(actions: &[Action]) -> Vec<SeenReaction> {
    let seen = actions.iter().filter_map(|action| match action {
        Action::ReactionSeen(seen) => Some(*seen),
        _ => None,
    });
    seen.collect()
}

pub(super) fn results(actions: &[Action]) -> Vec<ReactionResult> {
    seen(actions).iter().map(|seen| seen.result).collect()
}

pub(super) fn outcomes(actions: &[Action]) -> Vec<ReactionLineOutcome> {
    let outcomes = actions.iter().filter_map(|action| match action {
        Action::ReactionLineDone(outcome) => Some(*outcome),
        _ => None,
    });
    outcomes.collect()
}
