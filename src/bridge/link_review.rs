use std::cell::Cell;
use std::num::NonZeroU64;

use super::cards::{GREEN, unix};
use super::components::MENU_OPTIONS;
use super::discord_text::OutsideText;
use super::last_seen::Presence;
use super::link_members_page::{LinkMembersView, Shows, TITLE, button};
use super::link_suggestions::{Candidate, ServerMember, Source};
use super::member_list::Membership;
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, PanelButton, Select, Style};
use super::{Action, Card, CardHead, Core, Link, PlayerUuid, Press, head};

// One card for each unlinked guild member, in the order of the list when the review started.
#[derive(Default)]
pub(super) struct LinkReview {
    players: Vec<PlayerUuid>,
    at: usize,
    // The member whom the card offered at its last draw, which Link links. The suggestion can
    // change before the card is drawn again.
    shown: Cell<Option<NonZeroU64>>,
    linked: usize,
    skipped: usize,
    // Why the last Link or pick made no link, such as a player who left the guild.
    refused: Option<String>,
    // Hypixel gave no answer to the read of the player on the card.
    read_failed: bool,
}

impl LinkReview {
    pub(super) fn read_failed(&mut self, uuid: PlayerUuid) {
        if self.players.get(self.at) == Some(&uuid) {
            self.read_failed = true;
        }
    }
}

fn reason(source: Source) -> &'static str {
    match source {
        Source::Profile => "Their Hypixel profile names this Discord account.",
        Source::ProfileName => {
            "Their Hypixel profile names this display name, not the username. Check that it's them."
        }
        Source::Name => "Same name as their Minecraft name. Check that it's them.",
    }
}

fn member_line(member: &ServerMember) -> String {
    format!(
        "**{}** · @{}",
        OutsideText::from(member.shown()),
        OutsideText::from(member.username.as_str())
    )
}

impl Core {
    pub(super) fn start_review(&mut self, panel: NonZeroU64, start: Option<PlayerUuid>) {
        let players = self.unlinked_members();
        let at = start
            .and_then(|uuid| players.iter().position(|&player| player == uuid))
            .unwrap_or(0);
        if players.is_empty() {
            return;
        }
        let review = LinkReview {
            players,
            at,
            ..LinkReview::default()
        };
        self.link_show(panel, Shows::Review(review));
    }

    fn review_mut(&mut self, panel: NonZeroU64) -> Option<&mut LinkReview> {
        match &mut self.link_view_mut(panel)?.shows {
            Shows::Review(review) => Some(review),
            _ => None,
        }
    }

    fn review_target(&self, view: &LinkMembersView, review: &LinkReview) -> Option<NonZeroU64> {
        let uuid = *review.players.get(review.at)?;
        let suggestions = self.link_suggestions(view);
        let suggestion = suggestions.iter().find(|s| s.uuid == uuid)?;
        match suggestion.candidates.as_slice() {
            [only] => Some(only.member.discord),
            _ => None,
        }
    }

    pub(super) fn review_card(
        &self,
        panel: NonZeroU64,
        view: &LinkMembersView,
        review: &LinkReview,
    ) -> Vec<Block> {
        review.shown.set(self.review_target(view, review));
        let Some(&uuid) = review.players.get(review.at) else {
            return Vec::new();
        };
        let count = review.players.len();
        let facts = self.member_facts(uuid);
        let mut player = format!(
            "### {}\nRank **{}**",
            self.shown_name(&uuid),
            facts
                .rank
                .map_or_else(|| "not known yet".into(), ToString::to_string)
        );
        match facts.presence {
            Presence::Online => player.push_str(" · online now"),
            Presence::Seen(at) => player.push_str(&format!(" · seen <t:{}:R>", unix(at))),
            Presence::NotSeen => {}
        }
        let mut blocks = vec![
            Block::Text(format!("{TITLE} · {} of {count}", review.at + 1)),
            Block::Header {
                text: player,
                avatar: Some(head(uuid)),
            },
        ];
        let suggestions = self.link_suggestions(view);
        let suggestion = suggestions.iter().find(|s| s.uuid == uuid);
        let candidates: &[Candidate] = suggestion.map_or(&[], |s| s.candidates.as_slice());
        let reading = self.profile_names.reading(uuid);
        match candidates {
            [] if suggestion.is_some_and(|s| s.search_failed) => blocks.push(Block::Text(
                "Discord didn't answer the search for their account. Pick their Discord member, \
                 or skip."
                    .into(),
            )),
            [] if reading => {}
            [] => blocks.push(Block::Text(
                "No suggestion. Pick their Discord member, or skip.".into(),
            )),
            [only] => {
                let mut text = format!(
                    "Suggested: {}\n-# {}",
                    member_line(&only.member),
                    reason(only.source)
                );
                let shared = suggestion.map_or(&[][..], |s| s.shared.as_slice());
                if !shared.is_empty() {
                    let names: Vec<String> = (shared.iter())
                        .map(|other| self.shown_name(other).to_string())
                        .collect();
                    text.push_str(&format!("\n-# Also suggested for {}.", names.join(", ")));
                }
                blocks.push(Block::Header {
                    text,
                    avatar: Some(only.member.avatar.clone()),
                });
            }
            many => {
                let mut lines = vec![format!(
                    "{} candidates. Pick the right one in the menu.",
                    many.len()
                )];
                lines.extend(
                    (many.iter().take(MENU_OPTIONS))
                        .map(|c| format!("{} · {}", member_line(&c.member), reason(c.source))),
                );
                blocks.push(Block::Text(lines.join("\n")));
            }
        }
        if reading {
            blocks.push(Block::Text("-# Reading their Hypixel profile…".into()));
        } else if review.read_failed {
            blocks.push(Block::Text(
                "The Hypixel API didn't answer. Go back and pick this member again to retry."
                    .into(),
            ));
        }
        blocks.push(Block::Select(Select::Member {
            id: Control::Page(Area::LinkMembers, "member".into()).id(panel),
            placeholder: if candidates.len() == 1 {
                "Not right? Pick their Discord member".into()
            } else {
                "Pick their Discord member".into()
            },
        }));
        if let Some(refused) = &review.refused {
            blocks.push(Block::Text(refused.clone()));
        }
        blocks.push(Block::Text(format!(
            "-# {} linked · {} skipped",
            review.linked, review.skipped
        )));
        blocks
    }

    pub(super) fn review_buttons(
        &self,
        panel: NonZeroU64,
        view: &LinkMembersView,
        review: &LinkReview,
    ) -> Vec<PanelButton> {
        vec![
            button(panel, "skip", "Skip", Style::Secondary),
            PanelButton {
                disabled: self.review_target(view, review).is_none(),
                ..button(panel, "link", "Link", Style::Success)
            },
        ]
    }

    // A pick links at once, as Link does for the suggestion.
    pub(super) fn review_pick(&mut self, panel: NonZeroU64, press: &Press) -> Vec<Action> {
        let Some(discord) = press.values.first().and_then(|value| value.parse().ok()) else {
            return Vec::new();
        };
        if press.bots.contains(&discord) {
            if let Some(review) = self.review_mut(panel) {
                review.refused = Some(format!("<@{discord}> is a bot. Pick their own account."));
            }
            return Vec::new();
        }
        self.review_link_to(panel, discord, press.user)
    }

    pub(super) fn review_skip(&mut self, panel: NonZeroU64) {
        if let Some(review) = self.review_mut(panel) {
            review.skipped += 1;
        }
        self.review_next(panel);
    }

    pub(super) fn review_link(&mut self, panel: NonZeroU64, pressed_by: NonZeroU64) -> Vec<Action> {
        let shown = self.review_mut(panel).and_then(|review| review.shown.get());
        match shown {
            Some(discord) => self.review_link_to(panel, discord, pressed_by),
            None => Vec::new(),
        }
    }

    // A refused link keeps the card on the same member.
    fn review_link_to(
        &mut self,
        panel: NonZeroU64,
        discord: NonZeroU64,
        pressed_by: NonZeroU64,
    ) -> Vec<Action> {
        let Some(&uuid) = (self.review_mut(panel)).and_then(|review| review.players.get(review.at))
        else {
            return Vec::new();
        };
        let player = self.shown_name(&uuid);
        match self.membership(uuid) {
            // The role sync leaves the guild roles of a renamed member as they are.
            Membership::In | Membership::MaybeRenamed => {}
            Membership::Outside => {
                if let Some(review) = self.review_mut(panel) {
                    review.skipped += 1;
                }
                self.review_next(panel);
                if let Some(review) = self.review_mut(panel) {
                    review.refused = Some(format!(
                        "{player} isn't in the guild anymore, so they weren't linked."
                    ));
                }
                return Vec::new();
            }
            Membership::Unknown => {
                if let Some(review) = self.review_mut(panel) {
                    review.refused = Some(format!(
                        "The bridge can't check right now that {player} is still in the guild. \
                         Try again in a moment."
                    ));
                }
                return Vec::new();
            }
        }
        match self.link_from_page(Link { discord, uuid }, pressed_by) {
            Ok(made) => {
                if let Some(review) = self.review_mut(panel) {
                    review.linked += 1;
                }
                self.review_next(panel);
                made
            }
            Err(refused) => {
                if let Some(review) = self.review_mut(panel) {
                    review.refused = Some(refused);
                }
                Vec::new()
            }
        }
    }

    // Members linked in the meantime need no card.
    fn review_next(&mut self, panel: NonZeroU64) {
        let linked: Vec<PlayerUuid> = self.links.all().iter().map(|link| link.uuid).collect();
        let Some(review) = self.review_mut(panel) else {
            return;
        };
        review.refused = None;
        review.read_failed = false;
        review.at += 1;
        while review
            .players
            .get(review.at)
            .is_some_and(|uuid| linked.contains(uuid))
        {
            review.at += 1;
        }
        if review.at >= review.players.len() {
            let shows = Shows::Summary {
                linked: review.linked,
                skipped: Some(review.skipped),
            };
            self.link_show(panel, shows);
        }
    }

    // A link made here never replaces a link. Someone on the page made it, so the linked member
    // gets no notice.
    pub(super) fn link_from_page(
        &mut self,
        link: Link,
        pressed_by: NonZeroU64,
    ) -> Result<Vec<Action>, String> {
        let player = self.link_name(&link);
        if let Some(other) = self.links.of_discord(link.discord) {
            return Err(format!(
                "<@{}> is linked to {} already. Pick someone else.",
                link.discord,
                self.link_name(other)
            ));
        }
        if let Some(other) = self.link_of_uuid(link.uuid) {
            return Err(format!(
                "{player} is linked to <@{}> already.",
                other.discord
            ));
        }
        let entry = Card::entry(
            GREEN,
            Some(CardHead::Thumbnail(link.uuid)),
            "Link members",
            &format!("<@{}> is linked to {player}.", link.discord),
            &[("By", format!("<@{pressed_by}>"))],
            link.uuid.as_str(),
        );
        let mut actions = vec![Action::audit(entry)];
        let (linked, _) = self.make_link(link);
        actions.extend(linked);
        Ok(actions)
    }
}
