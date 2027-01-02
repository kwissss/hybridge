// With auto-link, a press on Join first tries to link a member without a link. The players on the
// waitlist are not in the guild, so only the cards of a competition do this.
use std::num::NonZeroU64;
use std::time::Instant;

use crate::bridge::cards::RED;
use crate::bridge::commands::link::LINK;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::head_emojis::HEAD_GAP;
use crate::bridge::head_places::head_place;
use crate::bridge::join_links::StoredName;
use crate::bridge::linked_sign_ups::linked_and;
use crate::bridge::member_searches::discord_username;
use crate::bridge::questions::{Question, Read};
use crate::bridge::{
    Action, Button, ButtonKind, Caller, Card, Cause, CommandAnswer, Core, Link, Mark, PlayerUuid,
    Press, Requester, Response,
};

use super::answers::SignUp;

const UNLINK: &str = "competition-unlink:";

// A press on Join that waits for the Hypixel profile of the one guild member who has the
// member's name.
pub(super) struct JoinPress {
    member: NonZeroU64,
    username: String,
    requester: Requester,
    competition: u64,
}

// The button under the answer about the link. Its ID has all that it needs after a restart.
pub(in crate::bridge) struct UndoAutoLink {
    link: Link,
    // Only when the press made the sign-up.
    signed_up: Option<u64>,
}

impl UndoAutoLink {
    pub(in crate::bridge) fn parse(id: &str) -> Option<Self> {
        let mut parts = id.strip_prefix(UNLINK)?.splitn(3, ':');
        let link = Link {
            discord: parts.next()?.parse().ok()?,
            uuid: PlayerUuid::parse(parts.next()?)?,
        };
        let signed_up = match parts.next() {
            Some(id) => Some(id.parse().ok()?),
            None => None,
        };
        Some(Self { link, signed_up })
    }

    fn button(&self) -> Button {
        let Link { discord, uuid } = &self.link;
        let signed_up = (self.signed_up).map_or_else(String::new, |id| format!(":{id}"));
        Button {
            id: format!("{UNLINK}{discord}:{uuid}{signed_up}"),
            label: "Unlink",
            kind: ButtonKind::Red,
            emoji: None,
            disabled: false,
        }
    }
}

impl Core {
    fn press_may_link(&self, member: NonZeroU64) -> bool {
        self.settings.auto_link()
            && self.links.of_discord(member).is_none()
            && !self.competitions.unlinked.contains(&member)
    }

    // None when the press links nobody and sends no read.
    pub(super) fn auto_link_at_join(
        &mut self,
        press: &Press,
        competition: u64,
        now: Instant,
    ) -> Option<Vec<Action>> {
        if !self.press_may_link(press.user) {
            return None;
        }
        let joined = JoinPress {
            member: press.user,
            username: press.username.clone(),
            requester: Requester::press(press.interaction.clone()),
            competition,
        };
        match self.stored_name(&press.username) {
            StoredName::Player(uuid) => return Some(self.link_and_join(joined, uuid, now)),
            StoredName::Nobody => {}
            StoredName::NotSure | StoredName::Conflict => return None,
        }
        let uuid = self.only_member_named(&[&press.username, &press.name])?;
        let caller = Caller::Discord(press.user);
        if !self.settings.lookups() || self.cooling_down(&caller, LINK.name, now) {
            return None;
        }
        self.start_cooldown(&caller, LINK.name, LINK.cooldown, now);
        let (wait, requester) = joined.requester.waits(true);
        let joined = JoinPress {
            requester,
            ..joined
        };
        self.competitions.join_presses.push(uuid, joined);
        let mut actions: Vec<Action> = wait.into_iter().collect();
        let cause = Cause::CompetitionJoin(press.user);
        actions.extend(self.ask_hypixel(Question::DiscordName(uuid), cause, now));
        Some(actions)
    }

    // The guild member who has one of the names, if nobody else has one and a link can follow.
    fn only_member_named(&self, names: &[&str]) -> Option<PlayerUuid> {
        if !self.join_links.listed() {
            return None;
        }
        let members = self.listed_members();
        let mut named = members.iter().filter(|member| {
            let listed = member.name.plain();
            names.iter().any(|name| listed.eq_ignore_ascii_case(name))
        });
        match (named.next(), named.next()) {
            (Some(member), None) => member.uuid.filter(|uuid| self.can_link_member(*uuid)),
            _ => None,
        }
    }

    // The links, the bans, the guild, and the setting can change during the read.
    pub(in crate::bridge) fn join_press_read(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<String>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let named = (read.as_ref().ok())
            .and_then(|read| read.found.as_deref())
            .and_then(discord_username);
        let mut actions = Vec::new();
        for joined in self.competitions.join_presses.collect(uuid) {
            let names_member =
                (named.as_ref()).is_some_and(|named| named.eq_ignore_ascii_case(&joined.username));
            let links =
                names_member && self.press_may_link(joined.member) && self.can_link_member(uuid);
            actions.extend(if links {
                self.link_and_join(joined, uuid, now)
            } else {
                let JoinPress {
                    member,
                    requester,
                    competition,
                    ..
                } = joined;
                self.answer_card_press(member, Some(competition), SignUp::Join, requester, now)
            });
        }
        actions
    }

    // The answer tells the member about the link, so no notice follows.
    fn link_and_join(&mut self, joined: JoinPress, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let link = Link {
            discord: joined.member,
            uuid,
        };
        let linked = self.make_auto_link(&link);
        let (then, saved) = self.join_competition_after_link(
            &Caller::Discord(joined.member),
            joined.competition,
            now,
        );
        let sentence = format!(
            "{}{HEAD_GAP}Linked you to {}**{}**, because your Hypixel profile names this Discord account.",
            self.mark(Mark::Success),
            head_place(Some(uuid)),
            self.link_name(&link)
        );
        let undo = UndoAutoLink {
            link,
            signed_up: saved.as_ref().map(|_| joined.competition),
        };
        let card = Card {
            buttons: vec![undo.button()],
            undivided_buttons: true,
            ..linked_and(&sentence, then)
        };
        let mut actions = self.answer(joined.requester, CommandAnswer::on_discord(card).private());
        actions.extend(linked);
        actions.extend(saved);
        actions
    }

    pub(in crate::bridge) fn undo_auto_link(
        &mut self,
        press: Press,
        undo: UndoAutoLink,
        now: Instant,
    ) -> Vec<Action> {
        let UndoAutoLink { link, signed_up } = undo;
        let replace = |card| Action::Respond {
            interaction: press.interaction,
            response: Response::UpdateCard(card),
        };
        if let Some(text) = self.outdated(&link) {
            return vec![replace(self.refusal(text))];
        }
        let wall = self.wall_time(now);
        let competition = (signed_up)
            .and_then(|id| self.competitions.get(id))
            .filter(|one| one.open(wall) && one.players().any(|player| *player == link.uuid));
        let name = self.link_name(&link);
        let gone = format!(
            "{}{HEAD_GAP}You are no longer linked to {}**{name}**",
            self.mark(Mark::Success),
            head_place(Some(link.uuid)),
        );
        let (text, taken_back) = match competition {
            None => (format!("{gone}."), None),
            Some(one) => {
                let title = OutsideText::from(&one.name);
                if one.takes_sign_ups(wall) {
                    let text =
                        format!("{gone}, and **{name}** is no longer signed up for **{title}**.");
                    (text, Some(one.id))
                } else {
                    let text = format!(
                        "{gone}. **{name}** stays signed up for **{title}**, because sign-ups are closed. An admin can remove them."
                    );
                    (text, None)
                }
            }
        };
        let mut actions = vec![replace(Card::new(RED, None, vec![text], Vec::new()))];
        actions.extend(self.remove_link(&link));
        actions.extend(taken_back.and_then(|id| {
            self.competitions.change(id, |competition| {
                competition.sign_ups.remove(&link.uuid);
            })
        }));
        // Another press would link the same player again.
        self.competitions.unlinked.insert(link.discord);
        actions
    }
}
