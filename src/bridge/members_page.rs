use std::num::NonZeroU64;
use std::time::Instant;

use super::Press;
use super::answer_style::thousands;
use super::cards::unix;
use super::commands::{Level, valid_player_name};
use super::components::{MENU_OPTIONS, Paging, Parts};
use super::discord_text::OutsideText;
use super::guild_data::{GuildDataState, old_guild_data_note};
use super::hypixel_answers::Asked;
use super::last_seen::Presence;
use super::member_card::ShownCard;
use super::member_list::{ListWanted, Member, missing_list_line};
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Select, Style, button};
use super::{Action, Core, FormField, Mark, PanelResponse, PlayerUuid};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### {} Member list\nEach member, when they were last seen, and their link",
                core.mark(Mark::PageMemberList)
            )
        },
        button: "Open",
    }),
    opened: |core, _, now| core.members_opened(now),
    control: |core, pressed| {
        core.members_control(pressed.panel, pressed.action, pressed.press, pressed.now)
    },
    back: |core, panel| core.card_back(panel),
    needs_member_list: true,
    ..Page::new("members", Level::Officer, Blocks::Own(Core::members_page))
};

#[derive(Default)]
pub(super) struct MembersView {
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
        self.ask_guild_data(Asked::BySomebody, now)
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
                Some(uuid) => self.pick_member(panel, Some(uuid), value, press),
                None if valid_player_name(value) => self.pick_member(panel, None, value, press),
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
                return self.pick_member(panel, uuid, &player, press);
            }
            if let Some(view) = self.panels.view_mut::<MembersView>(panel) {
                view.found = Some(part.into());
            }
        }
        let Some(view) = self.panels.view::<MembersView>(panel) else {
            return Answer::Redraw(vec![]);
        };
        let members = self.members_by_rank();
        let rows = self.member_rows(&members);
        let turned = member_paging(&members, &rows, view.page).turned(action);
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
    ) -> Answer {
        match uuid {
            Some(uuid) => {
                self.member_picked(panel, uuid, press);
                Answer::Redraw(vec![])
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
        let members = self.members_by_rank();
        let online = members
            .iter()
            .filter_map(|member| member.uuid)
            .filter(|uuid| matches!(self.presence(*uuid), Presence::Online))
            .count();
        let rows = self.member_rows(&members);
        let view = self.panels.view::<MembersView>(panel);
        let page = view.map_or(0, |view| view.page);
        let paging = member_paging(&members, &rows, page);
        let mut lines = vec![format!("{} members · {online} online now", members.len())];
        let mut heading = None;
        let shown = paging.shown(&members);
        for (member, row) in shown.iter().zip(paging.shown(&rows)) {
            if heading != Some(member.rank) {
                heading = Some(member.rank);
                lines.push(rank_heading(member));
            }
            lines.push(row.clone());
        }
        let state = self.guild_data.state();
        if let GuildDataState::Old(at) = state {
            lines.push(old_guild_data_note(self.wall_time(at)));
        } else if state != GuildDataState::Unread
            && let Some(why) = state.waiting()
        {
            lines.push(format!("-# {why}"));
        }
        lines.extend(paging.line());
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

    fn member_rows(&self, members: &[Member]) -> Vec<String> {
        members
            .iter()
            .map(|member| self.member_row(member))
            .collect()
    }

    // A pending member has no UUID yet, so nothing shows their last seen time or link.
    fn member_row(&self, member: &Member) -> String {
        let shown = &member.name;
        let offline = self.mark(Mark::Offline);
        let Some(uuid) = member.uuid else {
            return format!("{offline} {shown}");
        };
        let facts = self.member_facts(uuid);
        let mut row = match facts.presence {
            Presence::Online => format!("{} {shown}", self.mark(Mark::Online)),
            Presence::Seen(at) => format!("{offline} {shown} · seen <t:{}:R>", unix(at)),
            Presence::NotSeen => format!("{offline} {shown}"),
        };
        if let Some(link) = facts.link {
            row.push_str(&format!(" · <@{}>", link.discord));
        }
        if let Some(notice) = facts.away {
            row.push_str(&format!(" · away until <t:{}:f>", unix(notice.until)));
        }
        if let Some((experience, joined)) = facts.experience.zip(facts.joined) {
            row.push_str(&format!(
                " · {} guild experience in 7 days · joined <t:{}:D>",
                thousands(experience),
                unix(joined)
            ));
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

// Each row with its line break, and with the heading of its rank where the rank starts.
fn member_paging(members: &[Member], rows: &[String], page: usize) -> Paging {
    let lengths = members
        .iter()
        .zip(rows)
        .enumerate()
        .map(|(index, (member, row))| {
            let starts = index == 0 || members[index - 1].rank != member.rank;
            let heading = if starts {
                rank_heading(member).len() + 1
            } else {
                0
            };
            row.len() + 1 + heading
        });
    Paging::new(lengths, page)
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
