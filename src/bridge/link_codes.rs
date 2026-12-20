use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::accounts::{Link, Links};
use super::cards::{GREEN, YELLOW};
use super::commands;
use super::directory::Player;
use super::discord_text::OutsideText;
use super::{Action, Card, CommandAnswer, Core, Requester};

// A link code works once, and only for this long.
const CODE_LIFETIME: Duration = Duration::from_secs(600);
// Letters and digits that no one mixes up, such as 0 and O.
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub(super) struct LinkCode {
    member: NonZeroU64,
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
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        self.links.codes.retain(|_, code| now < code.expires);
        let line = self.code_hint();
        self.answer_secret(requester, line, now, |core, token, requester| {
            core.give_link_code(member, code_from(token), requester, now)
        })
    }

    fn give_link_code(
        &mut self,
        member: NonZeroU64,
        code: String,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        let prefix = self.settings.command_prefix();
        // A code from a linked member switches their link to another account.
        let text = match self.links.of_discord(member) {
            Some(link) => format!(
                "You're linked to {}. To link another account instead, type `{prefix}link {code}` in guild chat within 10 minutes.",
                self.link_name(link)
            ),
            None => format!(
                "Type `{prefix}link {code}` in guild chat within 10 minutes to link your Minecraft account.{}",
                self.outside_guild_way()
            ),
        };
        let card = Card::titled(commands::link::LINK.title, &text, YELLOW);
        let answer = CommandAnswer::on_discord(card).private();
        let (actions, requester) = self.answer_kept(requester, answer, now);
        let waiting = LinkCode {
            member,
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
            requester: waiting,
            ..
        }) = self.links.take_code(code, now)
        else {
            let text = if code.is_empty() {
                self.code_hint()
            } else {
                "That link code is wrong or expired.".into()
            };
            return self.answer(requester, CommandAnswer::in_game(text), now);
        };
        // The player is the name as the player directory knows it.
        let Player { uuid, name: player } = author;
        let link = Link {
            discord: member,
            uuid,
        };
        let replaced = self.links.set(link.clone());
        let line = format!("{} is now linked to Discord.", player.plain());
        let mut actions = self.answer(requester, CommandAnswer::in_game(line), now);
        actions.extend(self.relinked(&replaced, &link));
        let card = Card::titled(
            commands::link::LINK.title,
            &format!("You are linked to {player}."),
            GREEN,
        );
        actions.extend(self.answer(waiting, CommandAnswer::on_discord(card).private(), now));
        actions.push(self.save_links());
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
        self.answer(
            waiting.requester,
            CommandAnswer::on_discord(card).private(),
            now,
        )
    }
}
