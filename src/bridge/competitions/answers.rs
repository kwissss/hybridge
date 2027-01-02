use std::num::NonZeroU64;
use std::time::{Instant, SystemTime};

use crate::bridge::answer_style::{decimals, duration};
use crate::bridge::bold::{bold, on_discord, without_bold};
use crate::bridge::cards::{GREEN, YELLOW, unix};
use crate::bridge::commands::Invocation;
use crate::bridge::directory::Player;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::full_standings::{Board, Standings, full_button};
use crate::bridge::in_game::GameLine;
use crate::bridge::linked_sign_ups::{AfterLink, SignUpPlace, link_first};
use crate::bridge::member_list::Membership;
use crate::bridge::{Action, Caller, Card, CommandAnswer, Core, PlayerUuid, Press, Requester};

use super::cards::{GONE, day, heading, signed_up};
use super::standings::{SHOWN, SHOWN_IN_GAME};
use super::{Competition, Stage};

const TITLE: &str = "Competition";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::bridge) enum SignUp {
    Join,
    Leave,
}

impl SignUp {
    pub(super) fn parse(word: &str) -> Option<Self> {
        match word.to_lowercase().as_str() {
            "join" => Some(SignUp::Join),
            "leave" => Some(SignUp::Leave),
            _ => None,
        }
    }
}

// Neither an answer nor a refusal holds formatting, so the card shows each name as it is.
fn told(text: String) -> CommandAnswer {
    let shown = OutsideText::from(&text).to_string();
    let card = Card::titled(TITLE, &shown, GREEN);
    CommandAnswer::new(text, card)
}

impl Core {
    fn competition_refusal(&self, text: String) -> CommandAnswer {
        let card = self.refusal(OutsideText::from(&text).to_string());
        CommandAnswer::new(text, card)
    }

    pub(in crate::bridge) fn competition_command(
        &mut self,
        invocation: Invocation,
        now: Instant,
    ) -> Vec<Action> {
        let wall = self.wall_time(now);
        let action = (invocation.argument()).and_then(|word| SignUp::parse(&word));
        let Some(action) = action else {
            let answer = self.competition_shown(wall);
            return self.answer(invocation.requester, answer);
        };
        let target = self.sign_up_target(action, &invocation.caller, wall);
        let no_target = "There is no competition to sign up for.";
        let signed = self.sign_up(target, no_target, action, &invocation.caller, wall);
        let (answer, saved) = self.or_refusal(signed);
        let mut actions = self.answer(invocation.requester, answer);
        actions.extend(saved);
        actions
    }

    pub(in crate::bridge) fn competition_pressed(
        &mut self,
        press: Press,
        competition: Option<u64>,
        action: SignUp,
        now: Instant,
    ) -> Vec<Action> {
        let linked = (self.needs_link(press.user, competition, action, now))
            .and_then(|id| self.auto_link_at_join(&press, id, now));
        linked.unwrap_or_else(|| {
            let requester = Requester::press(press.interaction);
            self.answer_card_press(press.user, competition, action, requester, now)
        })
    }

    // The competition that only the missing link keeps the member out of, as far as is known.
    fn needs_link(
        &self,
        member: NonZeroU64,
        competition: Option<u64>,
        action: SignUp,
        now: Instant,
    ) -> Option<u64> {
        let wall = self.wall_time(now);
        competition.filter(|id| {
            action == SignUp::Join
                && self.links.of_discord(member).is_none()
                && (self.competitions.get(*id)).is_some_and(|one| one.takes_sign_ups(wall))
        })
    }

    pub(super) fn answer_card_press(
        &mut self,
        member: NonZeroU64,
        competition: Option<u64>,
        action: SignUp,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        if let Some(id) = self.needs_link(member, competition, action, now) {
            let card = link_first(SignUpPlace::Competition(id));
            return self.answer(requester, CommandAnswer::on_discord(card).private());
        }
        let caller = Caller::Discord(member);
        let signed = self.sign_up_on_card(&caller, competition, action, self.wall_time(now));
        let (answer, saved) = self.or_refusal(signed);
        let mut actions = self.answer(requester, answer.private());
        actions.extend(saved);
        actions
    }

    fn sign_up_on_card(
        &mut self,
        caller: &Caller,
        competition: Option<u64>,
        action: SignUp,
        wall: SystemTime,
    ) -> Result<(CommandAnswer, Option<Action>), String> {
        let open =
            competition.filter(|id| self.competitions.get(*id).is_some_and(|one| one.open(wall)));
        self.sign_up(open, GONE, action, caller, wall)
    }

    // What a press on Join does, for a member with a new link. A caller from the game needs no member
    // list.
    pub(in crate::bridge) fn join_competition_after_link(
        &mut self,
        caller: &Caller,
        id: u64,
        now: Instant,
    ) -> (AfterLink, Option<Action>) {
        let wall = self.wall_time(now);
        match self.sign_up_on_card(caller, Some(id), SignUp::Join, wall) {
            Ok((answer, saved)) => (AfterLink::SignedUp(answer.card_text()), saved),
            Err(refusal) => {
                let refusal = OutsideText::from(&refusal).to_string();
                (AfterLink::Refused(refusal), None)
            }
        }
    }

    fn or_refusal(
        &self,
        signed: Result<(CommandAnswer, Option<Action>), String>,
    ) -> (CommandAnswer, Option<Action>) {
        signed.unwrap_or_else(|refusal| (self.competition_refusal(refusal), None))
    }

    // The running one, or else the next one. No two overlap.
    fn running_or_next(&self, wall: SystemTime) -> Option<&Competition> {
        self.first_open(wall, |_| true)
    }

    fn first_open(
        &self,
        wall: SystemTime,
        which: impl Fn(&Competition) -> bool,
    ) -> Option<&Competition> {
        (self.competitions.all.iter())
            .filter(|competition| competition.open(wall) && which(competition))
            .min_by_key(|competition| competition.first)
    }

    // While the running one takes no more sign-ups, a member can join the next one. A member leaves
    // the one that they can still join again first, because the other way is for good.
    fn sign_up_target(&self, action: SignUp, caller: &Caller, wall: SystemTime) -> Option<u64> {
        let target = match action {
            SignUp::Join => self.first_open(wall, |one| one.takes_sign_ups(wall)),
            SignUp::Leave => {
                let uuid = self.competitor(caller, action).ok();
                let own = |one: &Competition| one.players().any(|player| Some(*player) == uuid);
                self.first_open(wall, |one| own(one) && one.takes_sign_ups(wall))
                    .or_else(|| self.first_open(wall, own))
            }
        };
        let target = target.or_else(|| self.running_or_next(wall));
        target.map(|target| target.id)
    }

    // Only a member of the guild writes in guild chat.
    fn competitor(&self, caller: &Caller, action: SignUp) -> Result<PlayerUuid, String> {
        let member = match caller {
            Caller::Game(Player { uuid, .. }) => return Ok(*uuid),
            Caller::Discord(member) => member,
        };
        let Some(link) = self.links.of_discord(*member) else {
            return Err("You need a linked Minecraft account to sign up. Run /link first.".into());
        };
        if action == SignUp::Leave {
            return Ok(link.uuid);
        }
        match self.membership(link.uuid) {
            Membership::In => Ok(link.uuid),
            Membership::Outside => Err("Only guild members can sign up.".into()),
            Membership::MaybeRenamed => Err(
                "Hybridge can't tell yet whether you are in the guild. Log in to Hypixel, then \
                 try again in a few minutes."
                    .into(),
            ),
            Membership::Unknown => {
                Err("Hybridge doesn't know yet who is in the guild. Try again in a minute.".into())
            }
        }
    }

    // The error is the refusal, as plain text.
    fn sign_up(
        &mut self,
        id: Option<u64>,
        without: &str,
        action: SignUp,
        caller: &Caller,
        wall: SystemTime,
    ) -> Result<(CommandAnswer, Option<Action>), String> {
        let competition = id.and_then(|id| self.competitions.get(id)).ok_or(without)?;
        let uuid = self.competitor(caller, action)?;
        let (id, name) = (competition.id, competition.name_in_game());
        let player = self.shown_name(&uuid);
        let title = OutsideText::from(&competition.name);
        let card = |color: u32, does: &str, after: &str| {
            let text = format!("**{player}** {does} **{title}**{after}");
            Card::new(color, Some(uuid), vec![text], Vec::new())
        };
        let player = player.plain();
        if action == SignUp::Join && competition.removed_players.contains(&uuid) {
            return Err(format!(
                "{player} was removed from {name}. Ask an admin to change that."
            ));
        }
        let answer = match (action, competition.players().any(|player| *player == uuid)) {
            (SignUp::Join, false) if !competition.takes_sign_ups(wall) => {
                let last = competition.sign_up_until.unwrap_or(competition.last);
                return Err(format!(
                    "Sign-ups for {name} closed at the end of {} UTC.",
                    day(last)
                ));
            }
            (SignUp::Join, false) => {
                let signed = format!("{player} signed up for {name}. It");
                let change = next_change(competition, wall);
                let (line, post) = change.told(&signed, ".");
                let when = format!(". It {} {}.", change.does, change.live);
                CommandAnswer::new(line, card(GREEN, "signed up for", &when)).posted_as(post)
            }
            (SignUp::Leave, true) if !competition.takes_sign_ups(wall) => {
                let left = |name: &str| {
                    format!(
                        "{player} is no longer signed up for {name}, and can't sign up again, \
                         because sign-ups are closed."
                    )
                };
                let line = left(&self.name_that_fits(&name, left));
                let closed = ", and can't sign up again, because sign-ups are closed.";
                CommandAnswer::new(line, card(YELLOW, "is no longer signed up for", closed))
            }
            (SignUp::Leave, true) => {
                let line = format!("{player} is no longer signed up for {name}.");
                CommandAnswer::new(line, card(YELLOW, "is no longer signed up for", "."))
            }
            (SignUp::Join, true) => {
                let line = format!("{player} is already signed up for {name}.");
                let card = card(GREEN, "is already signed up for", ".");
                return Ok((CommandAnswer::new(line, card), None));
            }
            (SignUp::Leave, false) => {
                let line = format!("{player} isn't signed up for {name}.");
                let card = card(GREEN, "isn't signed up for", ".");
                return Ok((CommandAnswer::new(line, card), None));
            }
        };
        let saved = self.competitions.change(id, |competition| {
            match action {
                SignUp::Join => competition.sign_ups.insert(uuid),
                SignUp::Leave => competition.sign_ups.remove(&uuid),
            };
        });
        Ok((answer, saved))
    }

    // The full standings, or the answer without them.
    pub(in crate::bridge) fn competition_standings(
        &self,
        id: u64,
        reader: Option<PlayerUuid>,
        wall: SystemTime,
    ) -> Result<Standings, Box<CommandAnswer>> {
        let Some(competition) = self.competitions.get(id) else {
            let gone = "This competition was cancelled, or its result is over a year old. \
                        /competition shows the latest one.";
            return Err(Box::new(self.competition_refusal(gone.into())));
        };
        if let Some(answer) = result_to_come(competition, wall) {
            return Err(Box::new(answer));
        }
        let board = self.standings(competition);
        if board.is_empty() {
            let name = competition.name_in_game();
            let nobody = format!("Nobody is signed up for {name}.");
            return Err(Box::new(told(nobody)));
        }
        let own = board.iter().position(|row| Some(row.uuid) == reader);
        let mut top = heading(competition);
        if let Some(row) = own.map(|index| &board[index]) {
            let (place, gain) = (row.place, decimals(row.weight));
            top.push_str(&format!("\nYou are **#{place}** with {gain} Coleweight."));
        }
        let running = competition.stage == Stage::Running;
        Ok(Standings {
            top,
            rows: board.iter().map(|row| self.standing_row(row)).collect(),
            own,
            note: self.daily_read().filter(|_| running),
        })
    }

    // The running competition, or else the one whose last reads still come, or else the next one,
    // or else the last result.
    fn competition_shown(&self, wall: SystemTime) -> CommandAnswer {
        let all = &self.competitions.all;
        let running = all.iter().filter(|one| one.stage == Stage::Running);
        // No two share a day, so one that waits for its last reads comes before one that is on.
        if let Some(competition) = running.max_by_key(|one| one.first) {
            return self.running_answer(competition, wall);
        }
        if let Some(next) = self.running_or_next(wall) {
            let change = next_change(next, wall);
            let change = NextChange {
                left: bold(change.left),
                ..change
            };
            let signed_up = signed_up(next.players().count());
            let hint = self.sign_up_hint(next, wall);
            let after = format!(". {signed_up} {hint}");
            let told = |name: &str| change.told(&bold(name), &after);
            let name = self.name_that_fits(&next.name_in_game(), |name| told(name).0);
            let (line, post) = told(&name);
            return CommandAnswer::new(line, self.open_card(next, wall)).posted_as(post);
        }
        let last = (all.iter())
            .filter(|competition| competition.stage == Stage::Ended)
            .max_by_key(|competition| competition.first);
        match last {
            Some(last) => {
                let (line, post) = self.result_line(last);
                CommandAnswer::new(line, self.result_card(last)).posted_as(post)
            }
            None => told("There is no competition yet. An admin can plan one with /config.".into()),
        }
    }

    fn running_answer(&self, competition: &Competition, wall: SystemTime) -> CommandAnswer {
        let (name, heading) = (competition.name_in_game(), heading(competition));
        if let Some(answer) = result_to_come(competition, wall) {
            return answer;
        }
        let end = competition.end();
        let board = self.standings(competition);
        let first = self.first_in_game(&board, 1);
        let change = next_change(competition, wall);
        let (line, post) = if board.is_empty() {
            let hint = self.sign_up_hint(competition, wall);
            let after = format!(". {hint}");
            let told = |name: &str| {
                change.told(&format!("Nobody has signed up for {name} yet. It"), &after)
            };
            told(&self.name_that_fits(&name, |name| told(name).0))
        } else if first.is_empty() {
            let told = |name: &str| {
                let nobody =
                    format!("Nobody who signed up for {name} has gained Coleweight yet. It");
                change.told(&nobody, ".")
            };
            told(&self.name_that_fits(&name, |name| told(name).0))
        } else {
            // The end of the line says how long the competition goes on, so with a long name fewer
            // players show.
            let told = |first: &str| change.told(&format!("{name}, {first},"), "");
            let words = self.settings.filtered_words();
            (2..=SHOWN_IN_GAME)
                .rev()
                .map(|count| told(&self.first_in_game(&board, count)))
                .find(|(line, _)| GameLine::fits_twice(&without_bold(line), words))
                .unwrap_or_else(|| told(&first))
        };
        let mut buttons = Vec::new();
        let mut heads = None;
        let rows = if board.is_empty() {
            signed_up(0)
        } else if first.is_empty() {
            "Nobody who signed up has gained Coleweight yet.".into()
        } else {
            let left_out = board.len().saturating_sub(SHOWN);
            buttons.extend(full_button(Board::Competition(competition.id), left_out));
            let (rows, shown) = self.standing_rows(&board);
            heads = Some(shown);
            rows
        };
        let end = unix(end);
        let mut sections = vec![
            format!("{heading}\n**Ends** · <t:{end}:F>, <t:{end}:R>"),
            rows,
        ];
        sections.extend(self.daily_read());
        let card = Card {
            waits: heads,
            ..Card::new(GREEN, None, sections, buttons)
        };
        CommandAnswer::new(line, card).posted_as(post)
    }

    // The name of a competition, cut until the game shows the whole line with it. The rest of the
    // line says how to sign up, or until when.
    pub(super) fn name_that_fits(&self, name: &str, line: impl Fn(&str) -> String) -> String {
        let words = self.settings.filtered_words();
        let cuts =
            (name.char_indices().rev()).map(|(end, _)| format!("{}…", name[..end].trim_end()));
        std::iter::once(name.to_string())
            .chain(cuts)
            .find(|name| GameLine::fits_twice(&without_bold(&line(name)), words))
            .unwrap_or_else(|| "…".into())
    }
}

// After the end, the last standings are not the result before the last reads are in.
fn result_to_come(competition: &Competition, wall: SystemTime) -> Option<CommandAnswer> {
    (competition.stage == Stage::Running && competition.end() <= wall).then(|| {
        let name = competition.name_in_game();
        let line = format!("{name} is over. The result comes within an hour.");
        let heading = heading(competition);
        let section = format!("{heading}\nIt is over. The result comes within an hour.");
        CommandAnswer::new(line, Card::new(GREEN, None, vec![section], Vec::new()))
    })
}

// If a competition starts or ends next, how long until then, and the live time of it.
struct NextChange {
    does: &'static str,
    left: String,
    live: String,
}

impl NextChange {
    // The line of an answer for the game, and its text for the bridge channel.
    fn told(&self, before: &str, after: &str) -> (String, String) {
        let Self { does, left, live } = self;
        (
            format!("{before} {does} in {left}{after}"),
            format!("{} {does} {live}{}", on_discord(before), on_discord(after)),
        )
    }
}

fn next_change(competition: &Competition, wall: SystemTime) -> NextChange {
    let (does, at) = match competition.stage {
        Stage::Planned => ("starts", competition.first),
        _ => ("ends", competition.end()),
    };
    NextChange {
        does,
        left: duration(at.duration_since(wall).unwrap_or_default()),
        live: format!("<t:{}:R>", unix(at)),
    }
}
