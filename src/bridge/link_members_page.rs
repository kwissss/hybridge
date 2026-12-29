use std::num::NonZeroU64;
use std::time::Instant;

use super::answer_style::plural;
use super::commands::{self, Level};
use super::components::{Paging, Parts};
use super::disabled::notice;
use super::link_review::LinkReview;
use super::link_suggestions::{ServerMember, ServerMemberRead, Source, Suggested, Suggestion};
use super::member_list::{ListWanted, Membership};
use super::panel_pages::{Answer, Area, Blocks, Control, Page, PagePress, Summary};
use super::panel_view::{Block, PanelButton, Select, Style, page_button};
use super::{Action, Core, Link, Mark, PlayerUuid};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |_, _| "Link members\nLink guild members to their Discord accounts".into(),
        button: "Open",
    }),
    opened: |core, opened| core.link_members_opened(opened.now),
    control: |core, pressed| core.link_members_control(pressed),
    back: |core, panel| {
        let inside = !matches!(core.link_view(panel)?.shows, Shows::List);
        inside.then(|| Control::Page(Area::LinkMembers, "list".into()))
    },
    buttons: |core, panel| core.link_members_buttons(panel),
    command: Some(&commands::force_link::FORCELINK),
    needs_member_list: true,
    ..Page::new(
        "link_members",
        Level::Admin,
        Mark::Link,
        Blocks::Own(|core, panel, _| core.link_members_page(panel)),
    )
};

#[derive(Default)]
pub(super) struct LinkMembersView {
    // Counted from 0, of the list or of the preview.
    page: usize,
    // None until Discord answers the read.
    server: Option<ServerMemberRead>,
    pub(super) suggested: Suggested,
    pub(super) shows: Shows,
}

#[derive(Default)]
pub(super) enum Shows {
    #[default]
    List,
    // The links that Link N suggested makes once confirmed, and whether a Confirm waited,
    // because the member list could not tell that each player is still in the guild.
    Preview {
        links: Vec<Link>,
        waited: bool,
    },
    Review(LinkReview),
    // How many links the review or the preview made, and how many members the review skipped.
    Summary {
        linked: usize,
        skipped: Option<usize>,
    },
}

impl LinkMembersView {
    pub(super) fn lacks_intent(&self) -> bool {
        self.server == Some(ServerMemberRead::NoIntent)
    }

    pub(super) fn server(&self) -> &[ServerMember] {
        match &self.server {
            Some(ServerMemberRead::Members(members)) => members,
            _ => &[],
        }
    }
}

pub(super) const TITLE: &str = "## Link members";

const READING_LIST: &str = "-# Reading the guild member list…";

pub(super) fn button(panel: NonZeroU64, action: &str, label: &str, style: Style) -> PanelButton {
    page_button(panel, Area::LinkMembers, action, label, style)
}

fn paging_buttons(paging: &Paging, panel: NonZeroU64) -> Vec<PanelButton> {
    match paging.buttons(panel, Area::LinkMembers) {
        Some(Block::Buttons(buttons)) => buttons,
        _ => Vec::new(),
    }
}

impl Core {
    fn link_members_opened(&mut self, now: Instant) -> Vec<Action> {
        self.want_member_list(ListWanted::Recent, now);
        self.profile_names.forget_old(now);
        let mut actions = Vec::new();
        if self.server_left() {
            actions.extend(self.server_members_read(ServerMemberRead::Failed, now));
        } else {
            actions.push(Action::ReadServerMembers { server: None });
        }
        actions
    }

    pub(super) fn server_members_read(
        &mut self,
        read: ServerMemberRead,
        now: Instant,
    ) -> Vec<Action> {
        for view in self.panels.views_mut::<LinkMembersView>() {
            if view.server.is_none() {
                view.server = Some(read.clone());
                view.suggested.clear();
            }
        }
        self.next_member_search(now)
    }

    pub(super) fn link_view(&self, panel: NonZeroU64) -> Option<&LinkMembersView> {
        self.panels.view::<LinkMembersView>(panel)
    }

    pub(super) fn link_view_mut(&mut self, panel: NonZeroU64) -> Option<&mut LinkMembersView> {
        self.panels.view_mut::<LinkMembersView>(panel)
    }

    fn link_members_page(&self, panel: NonZeroU64) -> Parts<'_> {
        let Some(view) = self.link_view(panel) else {
            return Vec::new().into();
        };
        match &view.shows {
            Shows::List => self.link_list(panel, view),
            Shows::Preview { links, waited } => {
                let (rows, paging) = preview_rows(self, links, view.page);
                let mut lines = vec![
                    TITLE.into(),
                    format!(
                        "**{} linked.** Their Hypixel profiles name these Discord accounts.",
                        members(links.len(), "gets", "get")
                    ),
                ];
                lines.extend(paging.shown(&rows).iter().cloned());
                lines.extend(paging.line());
                if *waited {
                    lines.push(
                        "The bridge can't check right now that these players are still in the \
                         guild. Try again in a moment."
                            .into(),
                    );
                }
                vec![Block::Text(lines.join("\n"))].into()
            }
            Shows::Review(review) => self.review_card(panel, view, review).into(),
            Shows::Summary { linked, skipped } => {
                let mut text = format!("{TITLE}\n**Linked {}.**", plural(*linked as u64, "member"));
                if let Some(skipped) = skipped {
                    text.push_str(&format!(" Skipped {skipped}."));
                }
                text.push_str(&match self.unlinked_members().len() {
                    0 if self.reading_member_list() => format!("\n{READING_LIST}"),
                    0 => "\n-# Every guild member is linked now.".into(),
                    left => format!(
                        "\n-# {} still not linked. Review again to pick their Discord accounts.",
                        members(left, "is", "are")
                    ),
                });
                vec![Block::Text(text)].into()
            }
        }
    }

    // A pending name can be an unlinked member's.
    fn reading_member_list(&self) -> bool {
        !self.member_list_known() || self.member_list_finding()
    }

    fn link_list(&self, panel: NonZeroU64, view: &LinkMembersView) -> Parts<'_> {
        let mut intro = format!(
            "{TITLE}\nLink guild members to their Discord accounts. A suggestion comes from the \
             Discord name on the player's Hypixel profile, or from a server member with the same \
             name."
        );
        if self.settings.lookups() {
            intro.push_str(" Picking a player reads their Hypixel profile.");
        }
        let mut parts = Parts::from(vec![Block::Text(intro), Block::Divider { big: false }]);
        match &view.server {
            None => parts.push(Block::Text(
                "-# Reading the server members from Discord…".into(),
            )),
            Some(ServerMemberRead::NoIntent) => {
                let quote = parts.mark_problem_and_quote(&notice(
                    &self.mark(Mark::Warning),
                    "Name matches are off",
                    "until the bot has the Server Members intent. Turn it on under Bot in the \
                     Discord Developer Portal.",
                ));
                parts.push(Block::Text(quote));
            }
            Some(ServerMemberRead::Failed) => parts.push(Block::Text(
                "Discord didn't send the server members. Open the page again.".into(),
            )),
            Some(ServerMemberRead::Members(_)) => {}
        }
        let suggestions = self.link_suggestions(view);
        let reading_list = self.reading_member_list();
        if suggestions.is_empty() {
            parts.push(Block::Text(match reading_list {
                true => READING_LIST.into(),
                false => "Every guild member is linked.".into(),
            }));
            return parts;
        }
        let suggested = suggestions
            .iter()
            .filter(|suggestion| !suggestion.candidates.is_empty())
            .count();
        let rows = self.suggestion_rows(&suggestions);
        let paging = Paging::of_rows(&rows, view.page);
        let mut lines = vec![format!(
            "**{}** · {}",
            members(suggestions.len(), "isn't linked", "aren't linked"),
            plural(suggested as u64, "suggestion")
        )];
        lines.extend(paging.shown(&rows).iter().cloned());
        if view.lacks_intent() {
            let named = (suggestions.iter()).filter_map(|s| self.profile_names.named(&s.uuid));
            if let Some((done, all)) = self.member_searches.progress(named) {
                lines.push(format!(
                    "-# Looking for their Discord accounts… {done} of {all}"
                ));
            }
        }
        if suggestions.iter().any(|s| s.search_failed) {
            lines.push(
                "Open the page again in a few minutes to look for their Discord accounts.".into(),
            );
        }
        if reading_list {
            lines.push(READING_LIST.into());
        }
        lines.extend(paging.line());
        parts.push(Block::Text(lines.join("\n")));
        let shown = paging.shown(&suggestions);
        parts.push(Block::Select(Select::Choice {
            id: Control::Page(Area::LinkMembers, "pick".into()).id(panel),
            placeholder: "Pick a member to review".into(),
            options: shown
                .iter()
                .map(|s| (self.shown_name(&s.uuid).plain().into(), s.uuid.to_string()))
                .collect(),
            selected: String::new(),
        }));
        let proofs = suggestions.iter().filter(|s| s.proof().is_some()).count();
        let review = format!("Review {}", plural(suggestions.len() as u64, "member"));
        parts.push(Block::Buttons(vec![
            button(panel, "review", &review, Style::Primary),
            PanelButton {
                disabled: proofs == 0,
                ..button(
                    panel,
                    "suggested",
                    &format!("Link {proofs} suggested"),
                    Style::Secondary,
                )
            },
        ]));
        parts
    }

    fn suggestion_rows(&self, suggestions: &[Suggestion]) -> Vec<String> {
        suggestions
            .iter()
            .map(|suggestion| {
                let player = self.shown_name(&suggestion.uuid);
                let mut row = match suggestion.candidates.as_slice() {
                    [] if suggestion.search_failed => {
                        format!("{player} · Discord didn't answer")
                    }
                    [] => format!("{player} · no suggestion"),
                    [only] => format!(
                        "{player} → <@{}> · {}",
                        only.member.discord,
                        match only.source {
                            Source::Profile => "Hypixel profile",
                            Source::ProfileName => "display name on Hypixel profile",
                            Source::Name => "name match",
                        }
                    ),
                    many => format!("{player} · {} candidates", many.len()),
                };
                match suggestion.shared.len() {
                    0 => {}
                    1 => row.push_str(" · also suggested for another member"),
                    others => {
                        row.push_str(&format!(" · also suggested for {others} other members"))
                    }
                }
                row
            })
            .collect()
    }

    fn list_rows(&self, view: &LinkMembersView) -> Vec<String> {
        self.suggestion_rows(&self.link_suggestions(view))
    }

    fn link_members_buttons(&self, panel: NonZeroU64) -> Vec<PanelButton> {
        let Some(view) = self.link_view(panel) else {
            return Vec::new();
        };
        match &view.shows {
            Shows::List => paging_buttons(&Paging::of_rows(self.list_rows(view), view.page), panel),
            Shows::Preview { links, .. } => {
                let mut buttons = paging_buttons(&preview_rows(self, links, view.page).1, panel);
                let label = format!("Link {}", plural(links.len() as u64, "member"));
                buttons.push(button(panel, "confirm", &label, Style::Success));
                buttons
            }
            Shows::Review(review) => self.review_buttons(panel, view, review),
            Shows::Summary { .. } if !self.unlinked_members().is_empty() => {
                vec![button(panel, "again", "Review again", Style::Primary)]
            }
            Shows::Summary { .. } => Vec::new(),
        }
    }

    fn link_members_control(&mut self, pressed: &PagePress) -> Answer {
        let panel = pressed.panel;
        let value = pressed.press.values.first().map_or("", String::as_str);
        let pressed_by = pressed.press.user;
        let mut actions = Vec::new();
        match pressed.action {
            "list" => self.link_show(panel, Shows::List),
            "prev" | "next" => self.link_turn(panel, pressed.action),
            "review" | "again" => self.start_review(panel, None),
            "pick" => actions = self.link_picked(value, pressed),
            "suggested" => {
                let links = match self.link_view(panel) {
                    Some(view) => self.link_suggestions(view),
                    None => return Answer::Redraw(actions),
                }
                .iter()
                .filter_map(|s| {
                    s.proof().map(|discord| Link {
                        discord,
                        uuid: s.uuid,
                    })
                })
                .collect();
                let waited = false;
                self.link_show(panel, Shows::Preview { links, waited });
            }
            "confirm" => actions = self.confirm_suggested(panel, pressed_by),
            "member" => actions = self.review_pick(panel, pressed.press),
            "link" => actions = self.review_link(panel, pressed_by),
            "skip" => self.review_skip(panel),
            _ => {}
        }
        Answer::Redraw(actions)
    }

    // The menu can be older than the list, so the player can have left or got a link since.
    fn link_picked(&mut self, value: &str, pressed: &PagePress) -> Vec<Action> {
        let panel = pressed.panel;
        let unlinked = self.unlinked_members();
        match PlayerUuid::parse(value).filter(|uuid| unlinked.contains(uuid)) {
            Some(uuid) => {
                self.start_review(panel, Some(uuid));
                self.read_profile_name(uuid, pressed.press.user, pressed.now)
            }
            None => {
                self.link_show(panel, Shows::List);
                Vec::new()
            }
        }
    }

    pub(super) fn link_show(&mut self, panel: NonZeroU64, shows: Shows) {
        if let Some(view) = self.link_view_mut(panel) {
            view.shows = shows;
            view.page = 0;
        }
    }

    fn link_turn(&mut self, panel: NonZeroU64, action: &str) {
        let Some(view) = self.link_view(panel) else {
            return;
        };
        let paging = match &view.shows {
            Shows::Preview { links, .. } => preview_rows(self, links, view.page).1,
            _ => Paging::of_rows(self.list_rows(view), view.page),
        };
        if let (Some(page), Some(view)) = (paging.turned(action), self.link_view_mut(panel)) {
            view.page = page;
        }
    }

    // A pair that changed since the preview, such as a link made in the meantime or a player
    // who left the guild, is left out.
    fn confirm_suggested(&mut self, panel: NonZeroU64, pressed_by: NonZeroU64) -> Vec<Action> {
        let links = match self.link_view_mut(panel).map(|view| &mut view.shows) {
            Some(Shows::Preview { links, waited }) => {
                *waited = false;
                links.clone()
            }
            _ => return Vec::new(),
        };
        if links
            .iter()
            .any(|link| self.membership(link.uuid) == Membership::Unknown)
        {
            if let Some(Shows::Preview { waited, .. }) =
                self.link_view_mut(panel).map(|view| &mut view.shows)
            {
                *waited = true;
            }
            return Vec::new();
        }
        let mut actions = Vec::new();
        let mut linked = 0;
        for link in links {
            if self.membership(link.uuid) == Membership::Outside {
                continue;
            }
            if let Ok(made) = self.link_from_page(link, pressed_by) {
                actions.extend(made);
                linked += 1;
            }
        }
        let shows = Shows::Summary {
            linked,
            skipped: None,
        };
        self.link_show(panel, shows);
        actions
    }
}

fn preview_rows(core: &Core, links: &[Link], page: usize) -> (Vec<String>, Paging) {
    let rows: Vec<String> = links
        .iter()
        .map(|link| format!("{} → <@{}>", core.link_name(link), link.discord))
        .collect();
    let paging = Paging::of_rows(&rows, page);
    (rows, paging)
}

// "1 member is", "2 members are".
fn members(count: usize, one: &str, more: &str) -> String {
    let verb = if count == 1 { one } else { more };
    format!("{} {verb}", plural(count as u64, "member"))
}
