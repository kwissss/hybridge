use std::num::NonZeroU64;
use std::time::Instant;

use super::Press;
use super::cards::unix;
use super::commands::{Level, valid_player_name};
use super::components::{MENU_OPTIONS, Paging, Parts, missing_list_line};
use super::discord_text::OutsideText;
use super::hypixel_answers::Asked;
use super::last_seen::Presence;
use super::member_card::ShownCard;
use super::member_list::{ListWanted, Member};
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Select, Style, button};
use super::{Action, Cause, Core, FormField, Mark, PanelResponse, PlayerUuid};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |_, _| "Member list\nEach member, when they were last seen, and their link".into(),
        button: "Open",
    }),
    opened: |core, opened| core.members_opened(opened.now),
    control: |core, pressed| {
        core.members_control(pressed.panel, pressed.action, pressed.press, pressed.now)
    },
    back: |core, panel| core.card_back(panel),
    needs_member_list: true,
    ..Page::new(
        "members",
        Level::Officer,
        Mark::PageMemberList,
        Blocks::Own(Core::members_page),
    )
};

// How the list is sorted.
#[derive(Clone, Copy, Default, PartialEq)]
enum Order {
    #[default]
    Rank,
    // The member who has been away the longest comes first.
    LastSeen,
}

impl Order {
    const ALL: [Self; 2] = [Self::Rank, Self::LastSeen];

    fn label(self) -> &'static str {
        match self {
            Self::Rank => "Rank",
            Self::LastSeen => "Last seen",
        }
    }

    fn value(self) -> &'static str {
        match self {
            Self::Rank => "rank",
            Self::LastSeen => "last_seen",
        }
    }
}

#[derive(Default)]
pub(super) struct MembersView {
    order: Order,
    // Counted from 0.
    page: usize,
    // The part of a name that the panel last looked for, while it matched no member or several.
    found: Option<String>,
    // The member card that the panel shows in place of the list.
    pub(super) card: Option<ShownCard>,
}

impl Core {
    fn members_opened(&mut self, now: Instant) -> Vec<Action> {
        self.want_member_list(ListWanted::Recent, now);
        vec![]
    }

    pub(super) fn members_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        press: &Press,
        now: Instant,
    ) -> Answer {
        if let Some(answer) = self.card_control(panel, action, press, now) {
            return answer;
        }
        if action == "card" || action == "match" {
            let value = press.values.first().map(String::as_str).unwrap_or_default();
            return match PlayerUuid::parse(value) {
                Some(uuid) => self.pick_member(panel, Some(uuid), value, press, now),
                None if valid_player_name(value) => {
                    self.pick_member(panel, None, value, press, now)
                }
                None => Answer::Redraw(vec![]),
            };
        }
        if action == "find" {
            return Answer::Form(PanelResponse::Form {
                id: Control::Page(Area::Members, "found".into()).id(panel),
                title: "Find a member".into(),
                fields: vec![FormField {
                    label: "Name or part of a name".into(),
                    value: String::new(),
                    long: false,
                    max_length: 16,
                    required: true,
                }],
            });
        }
        if action == "found" {
            let part = press.values.first().map_or("", |value| value.trim());
            if let [member] = self.matching(part).as_slice() {
                let (uuid, player) = (member.uuid, member.name.plain().to_string());
                if let Some(view) = self.panels.view_mut::<MembersView>(panel) {
                    view.found = None;
                }
                return self.pick_member(panel, uuid, &player, press, now);
            }
            if let Some(view) = self.panels.view_mut::<MembersView>(panel) {
                view.found = Some(part.into());
            }
        }
        if action == "order" {
            let picked = press.values.first().map(String::as_str);
            if let Some(order) =
                (Order::ALL.into_iter()).find(|order| Some(order.value()) == picked)
                && let Some(view) = self.panels.view_mut::<MembersView>(panel)
            {
                view.order = order;
                view.page = 0;
            }
            return Answer::Redraw(vec![]);
        }
        let Some(view) = self.panels.view::<MembersView>(panel) else {
            return Answer::Redraw(vec![]);
        };
        let members = self.members_in(view.order);
        let rows = self.member_rows(&members, view.order);
        let turned = member_paging(&members, &rows, view.order, view.page).turned(action);
        if let (Some(page), Some(view)) = (turned, self.panels.view_mut::<MembersView>(panel)) {
            view.page = page;
        }
        Answer::Redraw(vec![])
    }

    // A pending member has no UUID yet, and the card follows the UUID.
    fn pick_member(
        &mut self,
        panel: NonZeroU64,
        uuid: Option<PlayerUuid>,
        name: &str,
        press: &Press,
        now: Instant,
    ) -> Answer {
        match uuid {
            Some(uuid) => {
                self.member_picked(panel, uuid, press);
                // An officer can open many cards in a row, so a failed read pauses the next ones.
                Answer::Redraw(if self.guild_data.failed_lately(now) {
                    vec![]
                } else {
                    self.ask_guild_data(Asked::BySomebody, Cause::MemberCard(press.user), now)
                })
            }
            None => Answer::Refusal(format!(
                "Hybridge is still looking up {}. Pick them again in a minute.",
                OutsideText::from(name)
            )),
        }
    }

    fn members_page(&self, panel: NonZeroU64, level: Level) -> Parts<'_> {
        if let Some(card) = self.card_blocks(panel) {
            return Parts::from(card);
        }
        let mut parts = Parts::from(self.member_list(panel));
        if level == Level::Admin {
            parts.push(Block::Divider { big: false });
            parts.settings(self.setting_fields(panel, Area::Members));
        }
        parts
    }

    fn member_list(&self, panel: NonZeroU64) -> Vec<Block> {
        let mut blocks = vec![
            Block::Text("## Member list".into()),
            Block::Divider { big: false },
        ];
        if !self.member_list_known() {
            let text = match self.member_list_missing() {
                Some(why) => missing_list_line(why),
                None if self.member_list_reading() => {
                    "-# Reading the member list from Hypixel…".into()
                }
                None => "Hypixel didn't send the member list. Open the page again.".into(),
            };
            blocks.push(Block::Text(text));
            return blocks;
        }
        let view = self.panels.view::<MembersView>(panel);
        let (order, page) = view.map_or_else(Default::default, |view| (view.order, view.page));
        let members = self.members_in(order);
        let online = members
            .iter()
            .filter_map(|member| member.uuid)
            .filter(|uuid| matches!(self.presence(*uuid), Presence::Online))
            .count();
        let rows = self.member_rows(&members, order);
        let paging = member_paging(&members, &rows, order, page);
        let mut lines = vec![format!("{} members · {online} online now", members.len())];
        let mut heading = None;
        let shown = paging.shown(&members);
        for (member, row) in shown.iter().zip(paging.shown(&rows)) {
            if order == Order::Rank && heading != Some(member.rank) {
                heading = Some(member.rank);
                lines.push(rank_heading(member));
            }
            lines.push(row.clone());
        }
        lines.extend(paging.line());
        if !shown.is_empty() {
            blocks.push(Block::Text("**Sort by**".into()));
            blocks.push(order_menu(panel, order));
        }
        blocks.push(Block::Text(lines.join("\n")));
        if !shown.is_empty() {
            blocks.push(picker(panel, "card", "Pick a member on this page", shown));
        }
        blocks.extend(paging.buttons(panel, Area::Members));
        if !shown.is_empty() {
            blocks.push(Block::Buttons(vec![button(
                panel,
                Control::Page(Area::Members, "find".into()),
                "Find a member",
                Style::Secondary,
            )]));
        }
        if let Some(part) = view.and_then(|view| view.found.as_ref()) {
            blocks.extend(self.found_members(panel, part));
        }
        blocks
    }

    // Members whom the bridge never saw come after those with a last seen time, and online
    // members come last. Members in the same place keep their order by rank.
    fn members_in(&self, order: Order) -> Vec<Member<'_>> {
        let mut members = self.members_by_rank();
        if order == Order::LastSeen {
            members.sort_by_cached_key(|member| {
                match member.uuid.map(|uuid| self.presence(uuid)) {
                    Some(Presence::Seen(at)) => (0, Some(at)),
                    Some(Presence::NotSeen) | None => (1, None),
                    Some(Presence::Online) => (2, None),
                }
            });
        }
        members
    }

    // The members whose name has the part in it, in any case.
    fn matching(&self, part: &str) -> Vec<Member<'_>> {
        let part = part.to_lowercase();
        let mut members = self.members_by_rank();
        members.retain(|member| member.name.plain().to_lowercase().contains(&part));
        members
    }

    fn found_members(&self, panel: NonZeroU64, part: &str) -> Vec<Block> {
        let matching = self.matching(part);
        let part = OutsideText::from(part);
        let line = match matching.len() {
            0 => return vec![Block::Text(format!("No member matches \"{part}\"."))],
            count if count > MENU_OPTIONS => format!(
                "{count} members match \"{part}\". The menu shows the first {MENU_OPTIONS}. \
                 Type more of the name to find the other {}.",
                count - MENU_OPTIONS
            ),
            1 => format!("1 member matches \"{part}\"."),
            count => format!("{count} members match \"{part}\"."),
        };
        let shown = &matching[..matching.len().min(MENU_OPTIONS)];
        vec![
            Block::Text(line),
            picker(panel, "match", "Pick a member who matches", shown),
        ]
    }

    fn member_rows(&self, members: &[Member], order: Order) -> Vec<String> {
        members
            .iter()
            .map(|member| self.member_row(member, order))
            .collect()
    }

    // A pending member has no UUID yet, so nothing shows their last seen time or link.
    fn member_row(&self, member: &Member, order: Order) -> String {
        let (shown, not_seen) = match order {
            Order::Rank => (member.name.to_string(), ""),
            Order::LastSeen => {
                let rank = (member.rank).map_or("rank not known yet".into(), ToString::to_string);
                (format!("{} · {rank}", member.name), " · not seen yet")
            }
        };
        let offline = self.mark(Mark::Offline);
        let Some(uuid) = member.uuid else {
            return format!("{offline} {shown}{not_seen}");
        };
        let facts = self.member_facts(uuid);
        let mut row = match facts.presence {
            Presence::Online => format!("{} {shown}", self.mark(Mark::Online)),
            Presence::Seen(at) => format!("{offline} {shown} · seen <t:{}:R>", unix(at)),
            Presence::NotSeen => format!("{offline} {shown}{not_seen}"),
        };
        if let Some(link) = facts.link {
            row.push_str(&format!(" · <@{}>", link.discord));
        }
        if let Some(notice) = facts.away {
            row.push_str(&format!(" · away until <t:{}:f>", unix(notice.until)));
        }
        if let Some(joined) = facts.joined {
            row.push_str(&format!(" · joined <t:{}:D>", unix(joined)));
        }
        row
    }
}

fn rank_heading(member: &Member) -> String {
    match member.rank {
        Some(rank) => format!("**{rank}**"),
        None => "**Rank not known yet**".into(),
    }
}

// Each row with its line break, and in the order by rank with the heading of its rank where the
// rank starts.
fn member_paging(members: &[Member], rows: &[String], order: Order, page: usize) -> Paging {
    let lengths = members
        .iter()
        .zip(rows)
        .enumerate()
        .map(|(index, (member, row))| {
            let starts =
                order == Order::Rank && (index == 0 || members[index - 1].rank != member.rank);
            let heading = if starts {
                rank_heading(member).len() + 1
            } else {
                0
            };
            row.len() + 1 + heading
        });
    Paging::new(lengths, page)
}

fn order_menu(panel: NonZeroU64, order: Order) -> Block {
    Block::Select(Select::Choice {
        id: Control::Page(Area::Members, "order".into()).id(panel),
        placeholder: "Sort by".into(),
        options: Order::ALL
            .map(|order| (order.label().into(), order.value().into()))
            .into(),
        selected: order.value().into(),
    })
}

// A menu of members that opens the card of the picked one. Discord takes each ID once in a
// message, so each menu has its own action.
fn picker(panel: NonZeroU64, action: &str, placeholder: &str, members: &[Member]) -> Block {
    Block::Select(Select::Choice {
        id: Control::Page(Area::Members, action.into()).id(panel),
        placeholder: placeholder.into(),
        options: members
            .iter()
            .map(|member| {
                let value = member
                    .uuid
                    .map_or(member.name.plain().to_string(), |uuid| uuid.to_string());
                (member.name.plain().to_string(), value)
            })
            .collect(),
        selected: String::new(),
    })
}
