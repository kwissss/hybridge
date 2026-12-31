use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::accounts::{Link, Links};
use super::cards::{GREEN, YELLOW};
use super::commands;
use super::directory::Player;
use super::discord_text::OutsideText;
use super::in_game::speaker;
use super::{Action, Card, CardHead, CommandAnswer, Core, Requester};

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
        let after = match self.links.of_discord(member) {
            Some(_) => "",
            None => self.outside_guild_way(),
        };
        self.link_code_after(member, username, "", after, requester, now)
    }

    // A code, with a line before it that says why the member gets one, and a sentence after it.
    pub(super) fn link_code_after(
        &mut self,
        member: NonZeroU64,
        username: &str,
        why: &str,
        after: &str,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        self.links.codes.retain(|_, code| now < code.expires);
        let line = self.code_hint();
        self.answer_secret(requester, line, |core, token, requester| {
            let code = code_from(token);
            let mut text = core.code_text(member, &code) + after;
            if !why.is_empty() {
                text = format!("{why}\n{text}");
            }
            core.give_link_code(member, username, code, text, requester, now)
        })
    }

    fn code_text(&self, member: NonZeroU64, code: &str) -> String {
        let prefix = self.settings.command_prefix();
        // A code from a linked member switches their link to another account.
        match self.links.of_discord(member) {
            Some(link) => format!(
                "You're linked to {}. To link another account instead, type `{prefix}link {code}` in guild chat within 10 minutes.",
                self.link_name(link)
            ),
            None => format!(
                "Type `{prefix}link {code}` in guild chat within 10 minutes to link your Minecraft account."
            ),
        }
    }

    fn give_link_code(
        &mut self,
        member: NonZeroU64,
        username: &str,
        code: String,
        text: String,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        let card = Card::titled(commands::link::LINK.title, &text, YELLOW);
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
        let card = Card::titled(
            commands::link::LINK.title,
            &format!("You are linked to {player}."),
            GREEN,
        );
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
        let card = commands::failure_card(commands::link::LINK.title, &text.to_string());
        self.answer(waiting.requester, CommandAnswer::on_discord(card).private())
    }
}
