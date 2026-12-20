use std::num::NonZeroU64;

use super::cards::{GREEN, unix};
use super::components::MENU_OPTIONS;
use super::discord_text::OutsideText;
use super::last_seen::Presence;
use super::link_members_page::{LinkMembersView, Shows, TITLE};
use super::link_suggestions::{Candidate, ServerMember, Source};
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, PanelButton, Select, Style, page_button};
use super::{Action, Card, CardHead, Core, Link, PlayerUuid, head};

// One card for each unlinked guild member, in the order of the list when the review started.
#[derive(Default)]
pub(super) struct Review {
    players: Vec<PlayerUuid>,
    at: usize,
    // The member picked in the menu for the shown player, in place of the suggestion.
    pick: Option<NonZeroU64>,
    linked: usize,
    skipped: usize,
    // Why the last press of Link made no link.
    refused: Option<String>,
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
    // The review starts at the picked member, or at the first.
    pub(super) fn start_review(&mut self, panel: NonZeroU64, start: Option<PlayerUuid>) {
        let players = self.unlinked_members();
        let at = start
            .and_then(|uuid| players.iter().position(|&player| player == uuid))
            .unwrap_or(0);
        if players.is_empty() {
            return;
        }
        let review = Review {
            players,
            at,
            ..Review::default()
        };
        self.link_show(panel, Shows::Review(review));
    }

    fn review_mut(&mut self, panel: NonZeroU64) -> Option<&mut Review> {
        match &mut self.link_view_mut(panel)?.shows {
            Shows::Review(review) => Some(review),
            _ => None,
        }
    }

    // The member that Link links: the pick, or the one suggestion.
    fn review_target(&self, view: &LinkMembersView, review: &Review) -> Option<NonZeroU64> {
        let uuid = *review.players.get(review.at)?;
        review.pick.or_else(|| {
            let suggestions = self.link_suggestions(view.server());
            let suggestion = suggestions.iter().find(|s| s.uuid == uuid)?;
            match suggestion.candidates.as_slice() {
                [only] => Some(only.member.member),
                _ => None,
            }
        })
    }

    pub(super) fn review_card(
        &self,
        panel: NonZeroU64,
        view: &LinkMembersView,
        review: &Review,
    ) -> Vec<Block> {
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
        let server = view.server();
        let suggestions = self.link_suggestions(server);
        let suggestion = suggestions.iter().find(|s| s.uuid == uuid);
        let candidates: &[Candidate] = suggestion.map_or(&[], |s| s.candidates.as_slice());
        let picked = review.pick.is_some() || !candidates.is_empty();
        match (review.pick, candidates) {
            (Some(pick), _) => blocks.push(match server.iter().find(|m| m.member == pick) {
                Some(member) => Block::Header {
                    text: format!("Picked: {}", member_line(member)),
                    avatar: Some(member.avatar.clone()),
                },
                None => Block::Text(format!("Picked: <@{pick}>")),
            }),
            (None, []) => blocks.push(Block::Text(
                "No suggestion. Pick their Discord member, or skip.".into(),
            )),
            (None, [only]) => {
                let mut text = format!(
                    "Suggested: {}\n-# {}",
                    member_line(only.member),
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
            (None, many) => {
                let mut lines = vec![format!(
                    "{} candidates. Pick the right one in the menu.",
                    many.len()
                )];
                lines.extend(
                    (many.iter().take(MENU_OPTIONS))
                        .map(|c| format!("{} · {}", member_line(c.member), reason(c.source))),
                );
                blocks.push(Block::Text(lines.join("\n")));
            }
        }
        blocks.push(Block::Select(Select::Member {
            id: Control::Page(Area::LinkMembers, "member".into()).id(panel),
            placeholder: if picked && candidates.len() < 2 {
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
        review: &Review,
    ) -> Vec<PanelButton> {
        let button = |action: &str, label: &str, style| {
            page_button(panel, Area::LinkMembers, action, label, style)
        };
        vec![
            button("skip", "Skip", Style::Secondary),
            PanelButton {
                disabled: self.review_target(view, review).is_none(),
                ..button("link", "Link", Style::Success)
            },
        ]
    }

    pub(super) fn review_pick(&mut self, panel: NonZeroU64, pick: Option<NonZeroU64>) {
        if let Some(review) = self.review_mut(panel) {
            review.pick = pick;
            review.refused = None;
        }
    }

    pub(super) fn review_skip(&mut self, panel: NonZeroU64) {
        if let Some(review) = self.review_mut(panel) {
            review.skipped += 1;
        }
        self.review_next(panel);
    }

    // A refused link keeps the card on the same member.
    pub(super) fn review_link(&mut self, panel: NonZeroU64, pressed_by: NonZeroU64) -> Vec<Action> {
        let Some(view) = self.link_view(panel) else {
            return Vec::new();
        };
        let Shows::Review(review) = &view.shows else {
            return Vec::new();
        };
        let (Some(&uuid), Some(discord)) = (
            review.players.get(review.at),
            self.review_target(view, review),
        ) else {
            return Vec::new();
        };
        match self.link_from_page(Link { discord, uuid }, pressed_by) {
            Ok(made) => {
                if let Some(review) = self.review_mut(panel) {
                    review.linked += 1;
                }
                self.review_next(panel);
                let mut actions = vec![self.save_links()];
                actions.extend(made);
                actions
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
        review.pick = None;
        review.refused = None;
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
        self.links.set(link.clone());
        let entry = Card::entry(
            GREEN,
            Some(CardHead::Thumbnail(link.uuid)),
            "Link members",
            &format!("<@{}> is linked to {player}.", link.discord),
            &[("By", format!("<@{pressed_by}>"))],
            link.uuid.as_str(),
        );
        let mut actions = vec![Action::audit(entry)];
        actions.extend(self.sync_link(&link));
        Ok(actions)
    }
}
