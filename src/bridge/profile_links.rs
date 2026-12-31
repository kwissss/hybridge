use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::accounts::{Link, LinkFinding};
use super::cards::{GREEN, unix};
use super::commands;
use super::directory::{Missing, Player, Unknown};
use super::discord_text::OutsideText;
use super::lookups::ONLY_MEMBERS;
use super::member_list::Membership;
use super::questions::{Question, Read};
use super::{Action, Caller, Card, Cause, CommandAnswer, Core, PlayerUuid, Requester};

// A player who sets the Discord name on Hypixel after a failed /link can try again this long after
// the last request.
const LINK_RETRY: Duration = Duration::from_secs(5 * 60);

const CODE_FOR_MEMBERS: &str = " The code works only for guild members.";

// A link through the Hypixel profile.
pub(super) struct ProfileLink {
    member: NonZeroU64,
    // The profile must name this Discord username.
    username: String,
    requester: Requester,
    fallback: Fallback,
}

// What the member gets when the profile cannot link them. A name without a player gives only the
// reason in each case. When the profile names the member but the player is linked to somebody else,
// `profile_link_taken` decides instead.
pub(super) enum Fallback {
    Reason,
    ReasonAndCode,
}

impl ProfileLink {
    fn cause(&self) -> Cause {
        Cause::command(&commands::link::LINK, &Caller::Discord(self.member))
    }
}

impl Core {
    // Linking through the Hypixel profile reads the Discord name that the player set there.
    pub(super) fn start_profile_link(
        &mut self,
        member: NonZeroU64,
        username: &str,
        player: String,
        requester: Requester,
        fallback: Fallback,
        now: Instant,
    ) -> Vec<Action> {
        if !self.settings.lookups() {
            let text = "Linking by Hypixel profile needs a Hypixel key. Run /link without a name to get a code instead.";
            return self.profile_link_failed(requester, text);
        }
        // A failed read is not kept, so without this each try in an outage sends a request. A code
        // needs no read and starts no cooldown.
        let caller = Caller::Discord(member);
        if let Some(refusal) = self.start_use(&commands::link::LINK, &caller, &requester, now) {
            return refusal;
        }
        let (wait, requester) = requester.waits(true);
        let mut actions: Vec<Action> = wait.into_iter().collect();
        let link = ProfileLink {
            member,
            username: username.to_string(),
            requester,
            fallback,
        };
        self.links.finding.push(&player, LinkFinding::Profile(link));
        actions.extend(self.find_uuid(&player, now));
        actions
    }

    pub(super) fn profile_link_found(
        &mut self,
        link: ProfileLink,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        match found {
            Ok(Player { uuid, name }) => {
                let cause = link.cause();
                self.links
                    .asking
                    .push(uuid, (link, name.plain().to_string()));
                self.ask_hypixel(Question::DiscordName(uuid), cause, now)
            }
            Err(unknown) => {
                let text = unknown.text().to_string();
                match unknown.missing {
                    Missing::Unavailable | Missing::Limited(_) => {
                        self.profile_link_unread(link, &text, now)
                    }
                    // Another try with the right name can still link.
                    Missing::Invalid | Missing::NoPlayer => {
                        self.profile_link_failed(link.requester, &text)
                    }
                }
            }
        }
    }

    // The UUID is the one that the Hypixel profile was fetched by.
    pub(super) fn profile_link_answered(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<String>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let question = Question::DiscordName(uuid);
        let mut actions = Vec::new();
        for (link, player) in self.links.asking.collect(uuid) {
            let shown = OutsideText::from(&player);
            let read = match read {
                Ok(read) => read,
                Err(text) => {
                    actions.extend(self.profile_link_unread(link, text, now));
                    continue;
                }
            };
            let text = match &read.found {
                Some(named) if named.eq_ignore_ascii_case(&link.username) => {
                    actions.extend(self.linked_by_profile(
                        link.member,
                        &link.username,
                        uuid,
                        link.requester,
                        &player,
                        now,
                    ));
                    continue;
                }
                // This is the kept answer, and the new one decides.
                _ if self.lookups.is_asking(&question) => {
                    self.links.asking.push(uuid, (link, player));
                    continue;
                }
                Some(_) => {
                    format!("{shown}'s Hypixel profile names another Discord account.")
                }
                None => format!(
                    "{shown}'s Hypixel profile names no Discord account. Set it in the game in the profile menu under Social Media."
                ),
            };
            let next = self.next_read(uuid, read.at);
            if now >= next {
                // Older times limit nothing.
                (self.links.asked_again).retain(|_, asked| now - *asked < LINK_RETRY);
                self.links.asked_again.insert(uuid, now);
                let cause = link.cause();
                self.links.asking.push(uuid, (link, player));
                actions.extend(self.ask_hypixel_again(question.clone(), cause, now));
                continue;
            }
            // The code needs no read.
            let text = format!(
                "{text} Hybridge can read the profile again <t:{}:R>.",
                unix(self.wall_time(next))
            );
            actions.extend(match link.fallback {
                Fallback::ReasonAndCode => self.link_code_after(
                    link.member,
                    &link.username,
                    &text,
                    "",
                    link.requester,
                    now,
                ),
                Fallback::Reason => {
                    let text = format!(
                        "{text} Guild members can run /link without a name to link with a code now."
                    );
                    self.profile_link_failed(link.requester, &text)
                }
            });
        }
        actions
    }

    // A limit holds the read back, so the time of the last read stays when the next one may go out.
    pub(super) fn profile_link_limited(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<String>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        self.links.asked_again.remove(&uuid);
        self.profile_link_answered(uuid, read, now)
    }

    // When a failed /link may ask Hypixel again, also after a request that failed.
    fn next_read(&self, uuid: PlayerUuid, read_at: Instant) -> Instant {
        let asked = self.links.asked_again.get(&uuid);
        asked.map_or(read_at, |asked| read_at.max(*asked)) + LINK_RETRY
    }

    fn linked_by_profile(
        &mut self,
        member: NonZeroU64,
        username: &str,
        uuid: PlayerUuid,
        requester: Requester,
        player: &str,
        now: Instant,
    ) -> Vec<Action> {
        // The username in the profile can belong to somebody else by now, so only a code or an
        // admin takes the player from another member.
        if (self.link_of_uuid(uuid)).is_some_and(|link| link.discord != member) {
            return self.profile_link_taken(member, username, uuid, requester, player, now);
        }
        let link = Link {
            discord: member,
            uuid,
        };
        let (linked, _) = self.make_link(link);
        let card = Card::titled(
            commands::link::LINK.title,
            &format!("You are linked to {}.", OutsideText::from(player)),
            GREEN,
        );
        let mut actions = self.answer(requester, CommandAnswer::on_discord(card).private());
        actions.extend(linked);
        actions
    }

    fn profile_link_taken(
        &mut self,
        member: NonZeroU64,
        username: &str,
        uuid: PlayerUuid,
        requester: Requester,
        player: &str,
        now: Instant,
    ) -> Vec<Action> {
        let taken = format!(
            "{} is already linked to another Discord account.",
            OutsideText::from(player)
        );
        let after = match self.membership(uuid) {
            Membership::In => "",
            Membership::Unknown | Membership::MaybeRenamed => CODE_FOR_MEMBERS,
            Membership::Outside => {
                let text = format!("{taken} Ask an admin to change it.");
                return self.profile_link_failed(requester, &text);
            }
        };
        self.link_code_after(member, username, &taken, after, requester, now)
    }

    // Hypixel or Mojang gave no answer, or no key reads the player.
    fn profile_link_unread(&mut self, link: ProfileLink, text: &str, now: Instant) -> Vec<Action> {
        if matches!(link.fallback, Fallback::Reason) {
            return self.profile_link_failed(link.requester, text);
        }
        // The member list can miss a member who joined a moment ago.
        let after = if text == ONLY_MEMBERS {
            CODE_FOR_MEMBERS
        } else {
            ""
        };
        self.link_code_after(
            link.member,
            &link.username,
            text,
            after,
            link.requester,
            now,
        )
    }

    fn profile_link_failed(&mut self, requester: Requester, text: &str) -> Vec<Action> {
        let card = commands::failure_card(commands::link::LINK.title, text);
        self.answer(requester, CommandAnswer::on_discord(card).private())
    }
}
