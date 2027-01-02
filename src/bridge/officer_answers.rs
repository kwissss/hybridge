// The private answer to an officer's command says what Hybridge did to whom. Its texts differ from
// the ones of the log channel.
use super::cards::{RED, YELLOW};
use super::commands::guild;
use super::directory::{Player, valid_player_name};
use super::discord_text::OutsideText;
use super::guild_commands::{NO_ANSWER, Outcome};
use super::head_places::head_place;
use super::line_parser::skip_bracketed;
use super::officer_actions::{OfficerAction, Work};
use super::{Card, Core, Mark, PlayerUuid};

// Stands before the text of a wait.
pub(super) const HOURGLASS: &str = "⏳";

// The player's head, if the bridge knows the UUID, and the name in bold.
pub(super) fn bold_player(uuid: Option<PlayerUuid>, name: impl Into<OutsideText>) -> String {
    format!("{}**{}**", head_place(uuid), name.into())
}

pub(super) fn reason_fact(reason: &str) -> String {
    format!("**Reason** · {}", OutsideText::from(reason))
}

pub(super) fn answer_card(text: String, color: u32) -> Card {
    Card::new(color, None, vec![text], Vec::new())
}

// Hypixel's answer to an officer's guild command.
pub struct HypixelAnswer<'a> {
    pub(super) line: &'a str,
    player: &'a str,
    uuid: Option<PlayerUuid>,
}

impl<'a> HypixelAnswer<'a> {
    pub(super) fn new(action: &'a OfficerAction, line: &'a str) -> Self {
        Self {
            line,
            player: &action.player,
            uuid: action.player_uuid(),
        }
    }

    pub(super) fn player(&self) -> String {
        bold_player(self.uuid, self.player)
    }

    // The player as a part of the line names them, such as "[VIP] Steve", with the Hypixel rank.
    // Hypixel can know the player by an older name, which the current one replaces. None when the
    // part is no player.
    pub(super) fn named(&self, part: &str) -> Option<String> {
        Some(bold_player(self.uuid, self.ranked(part)?))
    }

    fn ranked(&self, part: &str) -> Option<String> {
        let part = part.strip_suffix('!').unwrap_or(part);
        let name = skip_bracketed(part);
        if !valid_player_name(name) {
            return None;
        }
        let rank = part.strip_suffix(name)?;
        let name = match name.eq_ignore_ascii_case(self.player) {
            true => name,
            false => self.player,
        };
        Some(format!("{rank}{name}"))
    }

    // The player of a line such as "[VIP] Steve was kicked from the guild by …", for a card with
    // the large head.
    pub(super) fn ranked_player(&self) -> OutsideText {
        let named = self.line.split_once(" was ");
        let ranked = named.and_then(|(player, _)| self.ranked(player));
        ranked.unwrap_or_else(|| self.player.into()).into()
    }

    // The player whom the line names between the two texts, when it has nothing else.
    pub(super) fn named_between(&self, before: &str, after: &str) -> Option<String> {
        self.named(self.line.strip_prefix(before)?.strip_suffix(after)?)
    }

    // A line that starts with the player, such as "[VIP] Steve is not in your guild!".
    fn starts_with_player(&self) -> Option<String> {
        let (player, rest) = self.line.split_once(" is ")?;
        let is_player = skip_bracketed(player).eq_ignore_ascii_case(self.player);
        let player = self.named(player).filter(|_| is_player)?;
        Some(format!("{player} is {}", OutsideText::from(rest)))
    }
}

// Why an officer's action does not run, in the words of the log channel and of the answer. Both are
// Discord text, and the answer adds the error icon.
#[derive(Clone)]
pub struct Refusal {
    pub(super) logged: String,
    shown: Vec<String>,
}

impl Refusal {
    pub(super) fn new(logged: String, shown: Vec<String>) -> Self {
        Self { logged, shown }
    }

    // A sentence with the player between the two texts.
    pub(super) fn about(before: &str, player: &Player, after: &str) -> Self {
        let Player { uuid, name } = player;
        let shown = bold_player(Some(*uuid), name.plain());
        Self {
            logged: format!("{before}{name}{after}"),
            shown: vec![format!("{before}{shown}{after}")],
        }
    }
}

impl From<String> for Refusal {
    fn from(text: String) -> Self {
        Self {
            shown: vec![text.clone()],
            logged: text,
        }
    }
}

impl From<&str> for Refusal {
    fn from(text: &str) -> Self {
        text.to_string().into()
    }
}

impl OfficerAction {
    pub(super) fn shown_player(&self) -> String {
        bold_player(self.player_uuid(), self.player.as_str())
    }

    pub(super) fn confirm_label(&self) -> &'static str {
        match self.work {
            Work::RemoveSavedLogin => "Remove login",
            _ => guild::name_check(self.definition).button,
        }
    }

    pub(super) fn cancelled(&self) -> Card {
        let what = match self.work {
            Work::RemoveSavedLogin => "the removal of the saved login".into(),
            _ => {
                let check = guild::name_check(self.definition);
                format!("{} {}", check.cancelled, self.shown_player())
            }
        };
        answer_card(format!("You cancelled {what}."), YELLOW)
    }
}

impl Core {
    pub(super) fn refusal(&self, refusal: impl Into<Refusal>) -> Card {
        let mut sections = refusal.into().shown;
        if let Some(first) = sections.first_mut() {
            *first = format!("{} {first}", self.mark(Mark::Error));
        }
        Card::new(RED, None, sections, Vec::new())
    }

    // None for a question from before an update, whose buttons did not name the command.
    pub(super) fn expired_question(&self, command: Option<&str>) -> Card {
        let again = match command {
            Some(name) => format!("`/{name}`"),
            None => "the command".into(),
        };
        self.refusal(format!("This question expired. Run {again} again."))
    }

    // The outcome of a guild command, with Hypixel's own line if there is one.
    pub(super) fn outcome_card(
        &self,
        action: &OfficerAction,
        line: &str,
        outcome: &Outcome,
    ) -> Card {
        let guild = guild::of(action.definition);
        let answer = HypixelAnswer::new(action, line);
        match outcome {
            Outcome::Answered(_) => {
                let (text, color) = (guild.success)(&answer);
                let text = text.unwrap_or_else(|| OutsideText::from(line).to_string());
                answer_card(text, color)
            }
            Outcome::Failed(reply) | Outcome::Forbidden(reply) => self.refusal(
                (guild.refusal)(&answer)
                    .or_else(|| answer.starts_with_player())
                    .unwrap_or_else(|| OutsideText::from(reply).to_string()),
            ),
            Outcome::NoAnswer => answer_card(NO_ANSWER.into(), YELLOW),
        }
    }
}
