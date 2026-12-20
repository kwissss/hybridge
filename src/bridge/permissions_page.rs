use std::num::NonZeroU64;

use super::answer_style::plural;
use super::commands::{self, Definition, Level};
use super::components::BUTTONS_IN_A_ROW;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, PagePress, Summary};
use super::panel_view::{Block, PanelButton, Select, Style, page_button};
use super::permissions::RolePermissions;
use super::{Core, Mark, Rank};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            let roles = match core.permissions.all().len() {
                0 => "No role has extra moderation commands".into(),
                count => format!(
                    "Extra moderation commands for {}",
                    plural(count as u64, "role")
                ),
            };
            format!(
                "### {} Command permissions\n{roles}",
                core.mark(Mark::PagePermissions)
            )
        },
        button: "Edit",
    }),
    control: |core, pressed| core.permissions_control(pressed),
    closed: |core, panel| {
        core.permissions.picked.remove(&panel);
    },
    ..Page::new(
        "permissions",
        Level::Admin,
        Blocks::Own(|core, panel, _| core.permissions_page(panel).into()),
    )
};

const NO_CEILING: &str = "none";

fn moderation_commands() -> impl Iterator<Item = &'static Definition> {
    commands::all().filter(|definition| definition.level == Level::Officer)
}

fn role_line(row: &RolePermissions, ceiling: Option<&Rank>) -> String {
    let commands = if row.commands.is_empty() {
        "no commands".to_string()
    } else {
        let names: Vec<String> = row.commands.iter().map(|name| format!("/{name}")).collect();
        names.join(", ")
    };
    let ranks = match ceiling {
        Some(rank) => format!("gives ranks up to {rank}"),
        None => "no rank ceiling".into(),
    };
    format!("<@&{}> · {commands} · {ranks}", row.role)
}

fn commands_text(commands: &[String]) -> String {
    if commands.is_empty() {
        return "none".into();
    }
    let names: Vec<String> = commands.iter().map(|name| format!("/{name}")).collect();
    names.join(", ")
}

impl Core {
    fn permissions_page(&self, panel: NonZeroU64) -> Vec<Block> {
        let mut blocks = vec![
            Block::Text(
                "## Permissions\nGive a role single moderation commands, or limit the highest rank it can give.".into(),
            ),
            Block::Divider { big: false },
        ];
        let rows = self.permissions.all();
        blocks.push(Block::Text(if rows.is_empty() {
            "No role has permissions yet.".into()
        } else {
            let lines: Vec<String> = rows
                .iter()
                .map(|row| role_line(row, self.rank_ceiling(&[row.role])))
                .collect();
            lines.join("\n")
        }));
        let picked = self.permissions.picked.get(&panel).copied();
        blocks.push(Block::Select(Select::Roles {
            id: Control::Page(Area::Permissions, "role".into()).id(panel),
            placeholder: "Pick a role to change".into(),
            selected: picked.into_iter().collect(),
            max: 1,
        }));
        let Some(role) = picked else {
            return blocks;
        };
        let row = self.permissions.of(role);
        let has = |name: &str| row.is_some_and(|row| row.commands.iter().any(|c| c == name));
        blocks.push(Block::Text(format!(
            "**Commands for <@&{role}>**\nMembers with this role can use the green ones."
        )));
        let toggles: Vec<PanelButton> = moderation_commands()
            .map(|definition| {
                let style = if has(definition.name) {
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
            match picked.and_then(|value| value.parse().ok()) {
                Some(role) => self.permissions.picked.insert(pressed.panel, role),
                None => self.permissions.picked.remove(&pressed.panel),
            };
            return Answer::Redraw(Vec::new());
        }
        let Some(&role) = self.permissions.picked.get(&pressed.panel) else {
            return Answer::Redraw(Vec::new());
        };
        if let Some(name) = pressed.action.strip_prefix("command:") {
            let Some(definition) = moderation_commands().find(|d| d.name == name) else {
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
                    let mut texts = (String::new(), String::new());
                    let part = core.permissions.change(role, |row| {
                        texts.0 = commands_text(&row.commands);
                        if row.commands.iter().any(|c| c == definition.name) {
                            row.commands.retain(|c| c != definition.name);
                        } else {
                            row.commands.push(definition.name.into());
                        }
                        texts.1 = commands_text(&row.commands);
                    });
                    Some((texts.0, texts.1, part))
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
