use std::collections::hash_map::DefaultHasher;
use std::fmt::Display;
use std::hash::{Hash, Hasher};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::accounts::{Link, Links};
use super::cards::{GREEN, YELLOW, unix};
use super::commands;
use super::directory::Player;
use super::discord_text::OutsideText;
use super::head_emojis::HEAD_GAP;
use super::head_places::head_place;
use super::in_game::speaker;
use super::marks::Mark;
use super::{Action, Card, CardHead, CommandAnswer, Core, PlayerUuid, Requester};

// A link code works once, and only for this long.
const CODE_LIFETIME: Duration = Duration::from_secs(600);
// Letters and digits that no one mixes up, such as 0 and O.
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub(super) struct LinkCode {
    member: NonZeroU64,
    // The player reads this name after !link, because members choose their display name freely.
    username: String,
    // Whose answer the use of the code replaces.
    requester: Requester,
    expires: Instant,
}

impl Links {
    fn take_code(&mut self, code: &str, now: Instant) -> Option<LinkCode> {
        self.codes
            .remove(&code.to_ascii_uppercase())
            .filter(|code| now < code.expires)
    }
}

// Discord's interaction token is a secret, so a code from it cannot be guessed.
fn code_from(token: &str) -> String {
    let mut hasher = DefaultHasher::new();
    token.hash(&mut hasher);
    let mut value = hasher.finish();
    (0..6)
        .map(|_| {
            let letter = CODE_ALPHABET[(value % CODE_ALPHABET.len() as u64) as usize];
            value /= CODE_ALPHABET.len() as u64;
            letter as char
        })
        .collect()
}

impl Core {
    pub(super) fn start_link(
        &mut self,
        member: NonZeroU64,
        username: &str,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        self.link_code_after(member, username, None, false, requester, now)
    }

    // A code, after the card that says why the member gets one.
    pub(super) fn link_code_after(
        &mut self,
        member: NonZeroU64,
        username: &str,
        why: Option<Card>,
        only_members: bool,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        self.links.codes.retain(|_, code| now < code.expires);
        let line = self.code_hint();
        self.answer_secret(requester, line, |core, token, requester| {
            let code = code_from(token);
            let card = core.code_card(&code, why, only_members, now);
            core.give_link_code(member, username, code, card, requester, now)
        })
    }

    fn code_card(&self, code: &str, why: Option<Card>, only_members: bool, now: Instant) -> Card {
        let why = why.unwrap_or_else(|| Card::new(YELLOW, None, Vec::new(), Vec::new()));
        let prefix = self.settings.command_prefix();
        let command = format!(
            "**Type this in the game to link your account:**\n```\n/gc {prefix}link {code}\n```"
        );
        let expires = unix(self.wall_time(now + CODE_LIFETIME));
        let mut detail = format!("-# The code expires <t:{expires}:R>.");
        if only_members {
            detail.push_str(" It works only for guild members.");
        }
        let sections = [why.sections, vec![command, detail]].concat();
        Card {
            undivided_buttons: true,
            ..Card::new(YELLOW, None, sections, why.buttons)
        }
    }

    pub(super) fn linked_card(&self, uuid: PlayerUuid, name: &impl Display) -> Card {
        let text = format!(
            "{}{HEAD_GAP}You are now linked to {}**{name}**.",
            self.mark(Mark::Success),
            head_place(Some(uuid))
        );
        let undo = "-# If this isn't your account, run `/unlink`.";
        Card::new(GREEN, None, vec![text, undo.into()], Vec::new())
    }

    fn give_link_code(
        &mut self,
        member: NonZeroU64,
        username: &str,
        code: String,
        card: Card,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        let answer = CommandAnswer::on_discord(card).private();
        let (actions, requester) = self.answer_kept(requester, answer);
        let waiting = LinkCode {
            member,
            username: username.into(),
            requester,
            expires: now + CODE_LIFETIME,
        };
        self.links.codes.insert(code, waiting);
        actions
    }

    // The sender of the guild chat line owns the Minecraft account, so the code links it.
    pub(super) fn redeem_link_code(
        &mut self,
        author: Player,
        code: &str,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        let Some(LinkCode {
            member,
            username,
            requester: waiting,
            ..
        }) = self.links.take_code(code, now)
        else {
            let text = if code.is_empty() {
                self.code_hint()
            } else {
                "That link code is wrong or expired.".into()
            };
            return self.answer(requester, CommandAnswer::in_game(text));
        };
        // The player is the name as the player directory knows it.
        let Player { uuid, name: player } = author;
        let link = Link {
            discord: member,
            uuid,
        };
        let (linked, replaced) = self.make_link(link);
        let line = format!(
            "{} is now linked to {} on Discord. Not yours? Use {}unlink.",
            player.plain(),
            speaker(&username, &username, self.settings.filtered_words()),
            self.settings.command_prefix()
        );
        let mut actions = self.answer(requester, CommandAnswer::in_game(line));
        actions.extend(linked);
        let card = self.linked_card(uuid, &player);
        actions.extend(self.answer(waiting, CommandAnswer::on_discord(card).private()));
        for old in replaced.iter().filter(|old| old.discord != member) {
            let text = format!(
                "<@{member}> is linked to {player} with a link code. It replaces the link of <@{}>.",
                old.discord
            );
            let head = CardHead::Thumbnail(uuid);
            let title = commands::link::LINK.title;
            let entry = Card::entry(GREEN, Some(head), title, &text, &[], uuid.as_str());
            actions.push(Action::audit(entry));
        }
        actions
    }

    fn code_hint(&self) -> String {
        format!(
            "Run /link on Discord to get a code, then type {}link <code> here.",
            self.settings.command_prefix()
        )
    }

    // Mojang cannot name the sender of the code, so the member who waits for it learns why.
    pub(super) fn link_code_unknown(
        &mut self,
        code: &str,
        text: &OutsideText,
        now: Instant,
    ) -> Vec<Action> {
        let Some(waiting) = self.links.take_code(code, now) else {
            return vec![];
        };
        let card = self.refusal(&text.to_string());
        self.answer(waiting.requester, CommandAnswer::on_discord(card).private())
    }
}
