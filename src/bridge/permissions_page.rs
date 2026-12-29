use std::num::NonZeroU64;

use super::answer_style::plural;
use super::commands::{self, Definition, Level};
use super::components::BUTTONS_IN_A_ROW;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, PagePress, Summary};
use super::panel_view::{Block, PanelButton, Select, Style, page_button};
use super::{Cause, Core, Mark, Rank};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            let roles = match core.permissions.all().len() {
                0 => "No role has permissions yet".into(),
                count => format!("Set for {}", plural(count as u64, "role")),
            };
            format!("Command permissions\n{roles}")
        },
        button: "Edit",
    }),
    opened: |core, opened| core.read_guild_ranks(Cause::CommandPermissions(opened.by), opened.now),
    control: |core, pressed| core.permissions_control(pressed),
    ..Page::new(
        "permissions",
        Level::Admin,
        Mark::PagePermissions,
        Blocks::Own(|core, panel, _| core.permissions_page(panel).into()),
    )
};

const NO_CEILING: &str = "none";

#[derive(Default)]
pub(super) struct PermissionsView {
    // The role that the panel changes.
    role: Option<NonZeroU64>,
}

fn moderation_commands() -> impl Iterator<Item = &'static Definition> {
    commands::all().filter(|definition| definition.level == Level::Officer)
}

fn grantable_commands() -> impl Iterator<Item = &'static Definition> {
    commands::all().filter(|definition| definition.grantable)
}

fn names(commands: &[String]) -> String {
    let names: Vec<String> = commands.iter().map(|name| format!("/{name}")).collect();
    names.join(", ")
}

impl Core {
    // The commands that the page gives the role, or None when it gives none.
    fn commands_text(&self, role: NonZeroU64) -> Option<String> {
        let row = self.permissions.of(role);
        let commands = row.map_or(&[][..], |row| &row.commands);
        if !self.is_officer_role(role) {
            return (!commands.is_empty()).then(|| names(commands));
        }
        let mut text = "every moderation command".to_string();
        let turned_off = row.map_or(&[][..], |row| &row.turned_off);
        if !turned_off.is_empty() {
            text.push_str(&format!(" but {}", names(turned_off)));
        }
        for definition in grantable_commands().filter(|&definition| self.allows(role, definition)) {
            text.push_str(&format!(" and /{}", definition.name));
        }
        Some(text)
    }

    pub(super) fn role_line(&self, role: NonZeroU64) -> String {
        let commands = self
            .commands_text(role)
            .unwrap_or_else(|| "no commands".into());
        let ranks = match self.rank_ceiling(&[role]) {
            Some(rank) => format!("gives ranks up to {rank}"),
            None => "no rank ceiling".into(),
        };
        format!("<@&{role}> · {commands} · {ranks}")
    }

    fn permissions_page(&self, panel: NonZeroU64) -> Vec<Block> {
        let mut blocks = vec![
            Block::Text(
                "## Permissions\nTurn single commands on or off for a role, or limit the highest rank it can give.".into(),
            ),
            Block::Divider { big: false },
        ];
        let rows = self.permissions.all();
        blocks.push(Block::Text(if rows.is_empty() {
            "No role has permissions yet.".into()
        } else {
            let lines: Vec<String> = rows.iter().map(|row| self.role_line(row.role)).collect();
            lines.join("\n")
        }));
        let picked = (self.panels.view::<PermissionsView>(panel)).and_then(|view| view.role);
        blocks.push(Block::Select(Select::Roles {
            id: Control::Page(Area::Permissions, "role".into()).id(panel),
            placeholder: "Pick a role to change".into(),
            selected: picked.into_iter().collect(),
            max: 1,
        }));
        let Some(role) = picked else {
            return blocks;
        };
        let line = if self.is_officer_role(role) {
            "Officer roles start with every moderation command. \
             Turn off the ones this role shouldn't use."
        } else {
            "Members with this role can use the green ones."
        };
        blocks.push(Block::Text(format!("**Commands for <@&{role}>**\n{line}")));
        let toggles: Vec<PanelButton> = moderation_commands()
            .map(|definition| {
                let style = if self.allows(role, definition) {
                    Style::Success
                } else {
                    Style::Secondary
                };
                let action = format!("command:{}", definition.name);
                page_button(
                    panel,
                    Area::Permissions,
                    &action,
                    &format!("/{}", definition.name),
                    style,
                )
            })
            .collect();
        for row in toggles.chunks(BUTTONS_IN_A_ROW) {
            blocks.push(Block::Buttons(row.to_vec()));
        }
        blocks.push(Block::Divider { big: false });
        for definition in grantable_commands() {
            let (label, style) = if self.allows(role, definition) {
                ("On", Style::Success)
            } else {
                ("Off", Style::Secondary)
            };
            let action = format!("command:{}", definition.name);
            blocks.push(Block::Section {
                text: format!("**/{}**\n{}.", definition.name, definition.description),
                button: page_button(panel, Area::Permissions, &action, label, style),
            });
        }
        let row = self.permissions.of(role);
        let ceiling = row.and_then(|row| row.rank_ceiling.as_ref());
        let picker = self.rank_picker(ceiling);
        let mut text = format!("**Highest rank that <@&{role}> may give**");
        if let Some(note) = picker.note {
            text.push('\n');
            text.push_str(&note);
        }
        blocks.push(Block::Text(text));
        let mut options = vec![("No rank ceiling".to_string(), NO_CEILING.to_string())];
        let mut selected = NO_CEILING.to_string();
        for rank in picker.ranks {
            let value = format!("rank:{}", rank.name.as_str());
            if rank.chosen {
                selected.clone_from(&value);
            }
            options.push((rank.name.as_str().into(), value));
        }
        blocks.push(Block::Select(Select::Choice {
            id: Control::Page(Area::Permissions, "rank".into()).id(panel),
            placeholder: "Highest rank".into(),
            options,
            selected,
        }));
        blocks
    }

    fn permissions_control(&mut self, pressed: &PagePress) -> Answer {
        let picked = pressed.press.values.first();
        if pressed.action == "role" {
            if let Some(view) = self.panels.view_mut::<PermissionsView>(pressed.panel) {
                view.role = picked.and_then(|value| value.parse().ok());
            }
            return Answer::Redraw(Vec::new());
        }
        let view = self.panels.view::<PermissionsView>(pressed.panel);
        let Some(role) = view.and_then(|view| view.role) else {
            return Answer::Redraw(Vec::new());
        };
        if let Some(name) = pressed.action.strip_prefix("command:") {
            let Some(definition) = moderation_commands()
                .chain(grantable_commands())
                .find(|d| d.name == name)
            else {
                return Answer::Redraw(Vec::new());
            };
            let what = format!("commands for <@&{role}>");
            let (panel, by, now) = (pressed.panel, pressed.press, pressed.now);
            return Answer::Redraw(self.change_kept(
                panel,
                by,
                now,
                what,
                Area::Permissions,
                |core| {
                    let text = |core: &Core| core.commands_text(role).unwrap_or("none".into());
                    let before = text(core);
                    let on = core.allows(role, definition);
                    let turns_off =
                        core.is_officer_role(role) && definition.level == Level::Officer;
                    let part = core.permissions.change(role, |row| {
                        row.commands.retain(|name| name != definition.name);
                        row.turned_off.retain(|name| name != definition.name);
                        match (turns_off, on) {
                            (true, true) => row.turned_off.push(definition.name.into()),
                            (false, false) => row.commands.push(definition.name.into()),
                            _ => {}
                        }
                    });
                    Some((before, text(core), part))
                },
            ));
        }
        if pressed.action == "rank" {
            let ceiling = picked
                .and_then(|value| value.strip_prefix("rank:"))
                .map(Rank::from);
            let what = format!("highest rank that <@&{role}> may give");
            let (panel, by, now) = (pressed.panel, pressed.press, pressed.now);
            return Answer::Redraw(self.change_kept(
                panel,
                by,
                now,
                what,
                Area::Permissions,
                |core| {
                    let old = core
                        .permissions
                        .of(role)
                        .and_then(|row| row.rank_ceiling.clone());
                    if ceiling == old {
                        return None;
                    }
                    let text = |rank: &Option<Rank>| {
                        rank.as_ref()
                            .map_or_else(|| "none".into(), ToString::to_string)
                    };
                    let (before, after) = (text(&old), text(&ceiling));
                    let part = core
                        .permissions
                        .change(role, |row| row.rank_ceiling = ceiling);
                    Some((before, after, part))
                },
            ));
        }
        Answer::Redraw(Vec::new())
    }
}
