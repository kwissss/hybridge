use std::num::NonZeroU64;
use std::time::Instant;

use super::accounts::{Link, LinkFinding};
use super::cards::{GREEN, unix};
use super::commands;
use super::directory::{Player, Unknown};
use super::discord_text::OutsideText;
use super::lookups::{PLAYER_TTL, Question, Read};
use super::{Action, Card, CommandAnswer, Core, PlayerUuid, Requester};

// A link through the Hypixel profile.
pub(super) struct ProfileLink {
    member: NonZeroU64,
    // The profile must name this Discord username.
    username: String,
    requester: Requester,
}

impl Core {
    // Linking through the Hypixel profile reads the Discord name that the player set there.
    pub(super) fn start_profile_link(
        &mut self,
        member: NonZeroU64,
        username: &str,
        player: String,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        if !self.settings.lookups() {
            let text = "Linking by Hypixel profile needs a Hypixel API key. Run /link without a name to get a code instead.";
            return self.profile_link_failed(requester, text);
        }
        let (wait, requester) = requester.waits(true);
        let mut actions: Vec<Action> = wait.into_iter().collect();
        let link = ProfileLink {
            member,
            username: username.to_string(),
            requester,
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
                self.links
                    .asking
                    .push(uuid, (link, name.plain().to_string()));
                self.ask_hypixel(Question::DiscordName(uuid), now)
            }
            Err(unknown) => self.profile_link_failed(link.requester, &unknown.text().to_string()),
        }
    }

    // The UUID is the one that the Hypixel profile was fetched by.
    pub(super) fn profile_link_answered(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<String>>, String>,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for (
            ProfileLink {
                member,
                username,
                requester,
            },
            player,
        ) in self.links.asking.collect(uuid)
        {
            let shown = OutsideText::from(&player);
            let named = read.as_ref().map(|read| (read.found.as_ref(), read.at));
            let text = match named {
                Ok((Some(named), _)) if named.eq_ignore_ascii_case(&username) => {
                    actions.extend(self.linked_by_profile(member, uuid, requester, &player));
                    continue;
                }
                Ok((Some(_), at)) => format!(
                    "{shown}'s Hypixel profile names another Discord account. {}",
                    self.other_ways(at)
                ),
                Ok((None, at)) => format!(
                    "{shown}'s Hypixel profile names no Discord account. Set it in the game in the profile menu under Social Media. {}",
                    self.other_ways(at)
                ),
                Err(text) => text.clone(),
            };
            actions.extend(self.profile_link_failed(requester, &text));
        }
        actions
    }

    // The kept answer hides a new name until then, and the code needs no read.
    fn other_ways(&self, read_at: Instant) -> String {
        format!(
            "Hybridge can read the profile again <t:{}:R>. Guild members can run /link without a name to link with a code now.",
            unix(self.wall_time(read_at + PLAYER_TTL))
        )
    }

    fn linked_by_profile(
        &mut self,
        member: NonZeroU64,
        uuid: PlayerUuid,
        requester: Requester,
        player: &str,
    ) -> Vec<Action> {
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

    fn profile_link_failed(&mut self, requester: Requester, text: &str) -> Vec<Action> {
        let card = commands::failure_card(commands::link::LINK.title, text);
        self.answer(requester, CommandAnswer::on_discord(card).private())
    }
}
