// A run that lets anyone message the bridge account, as Hypixel and an admin see it.
use super::panel::panel_press;
use super::*;

pub(super) const CONFIRM: &str = "confirm_message_privacy:account";
pub(super) const STARTED: &str = "Started. The result shows here within a minute.";
pub(super) const GOES_BACK: &str = "The bridge account goes back to Limbo.";
const ADVICE: &str =
    "Try again on the Bridge page, or run /privacy in the game as the bridge account.";

pub(super) struct Run {
    pub(super) core: Core,
    pub(super) now: Instant,
    pub(super) actions: Vec<Action>,
}

impl Run {
    // A bridge account in Limbo that waits for no answer, and an open Bridge page.
    pub(super) fn ready() -> Self {
        Self::of(settled_core())
    }

    pub(super) fn of((core, now): (Core, Instant)) -> Self {
        let mut run = Self {
            core,
            now,
            actions: Vec::new(),
        };
        run.event(Event::InLimbo(true));
        run.press("open:bridge_topic");
        run.actions.clear();
        run
    }

    pub(super) fn event(&mut self, event: Event) -> Vec<String> {
        let actions = self.core.handle(event, self.now);
        let seen = seen(&actions);
        self.actions.extend(actions);
        seen
    }

    pub(super) fn line(&mut self, text: &str) -> Vec<String> {
        self.event(line(text))
    }

    pub(super) fn press(&mut self, control: &str) -> Vec<String> {
        let event = match control.strip_prefix("open:") {
            Some(_) => panel::member_press(control, &[], &[ADMIN_ROLE], false, "t1"),
            None => panel_press(control, &[], "b1"),
        };
        self.event(event)
    }

    // The bridge gets a tick 10 times a second.
    pub(super) fn wait(&mut self, ms: u64) -> Vec<String> {
        assert_eq!(ms % 100, 0, "a wait of whole ticks");
        let mut seen = Vec::new();
        for _ in 0..ms / 100 {
            self.now += Duration::from_millis(100);
            seen.extend(self.event(Event::Tick));
        }
        seen
    }

    pub(super) fn menu(&mut self, container: i32, value: &str) -> Vec<String> {
        self.event(Event::GameMenuOpened(social_settings(container, value)))
    }

    // Up to the `privacy` in the lobby.
    pub(super) fn in_lobby() -> Self {
        let mut run = Self::ready();
        assert_eq!(run.press(CONFIRM), [&format!("reply: {STARTED}"), "lobby"]);
        assert_eq!(run.wait(1000), NOTHING);
        assert_eq!(run.event(Event::InLimbo(false)), ["privacy"]);
        run
    }

    // Up to the first menu, half a second after the `privacy`.
    pub(super) fn in_menu(value: &str) -> Self {
        let mut run = Self::in_lobby();
        assert_eq!(run.wait(500), NOTHING);
        assert_eq!(run.menu(1, value), NOTHING);
        run
    }

    // Up to the first click.
    pub(super) fn clicked(value: &str) -> Self {
        let mut run = Self::in_menu(value);
        assert_eq!(run.wait(2000), ["click 37 in 1"]);
        run
    }
}

pub(super) const NOTHING: [&str; 0] = [];

// What leaves for the game, and the texts of the private reply and of the audit card.
fn seen(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::SendInGame(line) => Some(line.clone()),
            Action::ClickInGameMenu { container, slot } => {
                Some(format!("click {slot} in {container}"))
            }
            Action::CloseGameMenu(container) => Some(format!("close {container}")),
            Action::Respond {
                response: Response::PrivateCard(card),
                ..
            } => Some(format!("reply: {}", card_text(card))),
            Action::EditResponse { card, .. } => Some(format!("result: {}", card_text(card))),
            Action::Audit { card, .. } => {
                let text = card_text(card);
                let result = text.rsplit_once("\n-# ").map_or("", |(result, _)| result);
                Some(format!("audit: {result}"))
            }
            _ => None,
        })
        .collect()
}

pub(super) fn done(result: &str) -> [String; 2] {
    [format!("result: {result}"), format!("audit: {result}")]
}

// The reply of a stop says what to do next too.
pub(super) fn stopped(result: &str) -> [String; 2] {
    [
        format!("result: {result}\n{ADVICE}"),
        format!("audit: {result}"),
    ]
}

// The text lines of the item, captured on 2026-12-30 with the value None.
pub(super) fn item(slot: u16, value: &str) -> GameMenuItem {
    let options = [
        "Max (Staff, Best Friends)",
        "High (Staff, Friends)",
        "Medium (Staff, Friends, Guild)",
        "Low (Staff, Friends, Guild, Party)",
        "None (Anyone)",
    ];
    let options = options.map(|option| {
        if option.starts_with(value) {
            format!("➠ {option}")
        } else {
            format!("   {option}")
        }
    });
    let mut lines: Vec<String> = ["Change who can private message you.", "", "Options:"]
        .map(String::from)
        .to_vec();
    lines.extend(options);
    lines.extend(["", "Click to change!"].map(String::from));
    GameMenuItem {
        slot,
        name: "Private Message Privacy".into(),
        lines,
    }
}

pub(super) fn other_item(slot: u16, name: &str) -> GameMenuItem {
    GameMenuItem {
        slot,
        name: name.into(),
        lines: vec!["Click to view!".into()],
    }
}

// The captured menu has the item twice.
pub(super) fn social_settings(container: i32, value: &str) -> GameMenu {
    GameMenu {
        container,
        title: "Social Settings".into(),
        items: vec![
            other_item(4, "Friend Request Privacy"),
            item(37, value),
            item(46, value),
            other_item(49, "Go Back"),
        ],
    }
}
