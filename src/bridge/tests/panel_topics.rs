use std::collections::HashMap;

use super::panel::{PANEL, linked_pages, open, panel_of, panel_press};
use super::*;

// Every control of the page in its order: menus, and buttons in rows or sections. The last row
// holds Back, and Reset to defaults while a setting of the page is changed.
fn controls(panel: &Panel) -> Vec<String> {
    panel
        .blocks
        .iter()
        .flat_map(|block| match block {
            Block::Section { button, .. } => vec![button.id.clone()],
            Block::Buttons(buttons) => buttons.iter().map(|button| button.id.clone()).collect(),
            Block::Select(
                Select::Channel { id, .. } | Select::Roles { id, .. } | Select::Choice { id, .. },
            ) => vec![id.clone()],
            _ => vec![],
        })
        .collect()
}

fn back_of(panel: &Panel) -> Option<String> {
    panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Buttons(buttons) => Some(buttons),
            _ => None,
        })
        .flatten()
        .find(|button| button.label == "Back")
        .map(|button| button.id.clone())
}

#[test]
fn every_page_is_reached_through_a_topic_and_back_leads_to_the_page_above() {
    let (mut core, now) = ready_core();
    let overview = open(&mut core, now);
    let mut links: HashMap<String, Vec<String>> = HashMap::new();
    let mut backs: HashMap<String, String> = HashMap::new();
    links.insert("overview".into(), linked_pages(&overview));
    let mut queue = linked_pages(&overview);
    while let Some(page) = queue.pop() {
        if links.contains_key(&page) {
            continue;
        }
        let shown = core.handle(panel_press(&format!("area:{page}"), &[], "b1"), now);
        let panel = panel_of(&shown);
        let back = back_of(panel).unwrap_or_else(|| panic!("{page} has no Back"));
        let prefix = format!("cfg:{PANEL}:area:");
        backs.insert(page.clone(), back.strip_prefix(&prefix).unwrap().into());
        let below: Vec<String> = linked_pages(panel)
            .into_iter()
            .filter(|linked| Some(linked.as_str()) != back.strip_prefix(&prefix))
            .collect();
        queue.extend(below.iter().cloned());
        links.insert(page, below);
    }
    assert_eq!(
        links["overview"],
        ["members_topic", "chat_topic", "staff", "bridge_topic"]
    );
    let mut reached: Vec<&str> = links.keys().map(String::as_str).collect();
    reached.sort_unstable();
    assert_eq!(
        reached,
        [
            "access",
            "auto_ranks",
            "bans",
            "bridge_topic",
            "channels",
            "chat_look",
            "chat_topic",
            "commands",
            "competitions",
            "joining",
            "limits",
            "link_members",
            "members",
            "members_topic",
            "messages",
            "motd",
            "news",
            "nicknames",
            "notifications",
            "overview",
            "permissions",
            "purge",
            "rank_roles",
            "roles",
            "staff",
        ]
    );
    for (page, back) in backs {
        assert!(links[&back].contains(&page), "{page} goes back to {back}");
    }
}

#[test]
fn access_has_only_the_role_menus_and_the_command_permissions_button() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let access = core.handle(panel_press("area:access", &[], "b1"), now);
    assert_eq!(
        controls(panel_of(&access)),
        [
            "cfg:900:set:discord.officer_roles",
            "cfg:900:set:discord.admin_roles",
            "cfg:900:area:permissions",
            "cfg:900:area:staff",
            "cfg:900:reset:access",
        ]
    );
}

#[test]
fn the_limits_page_has_the_daily_limits_and_the_approval_requests() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let limits = core.handle(panel_press("area:limits", &[], "b1"), now);
    assert_eq!(
        controls(panel_of(&limits)),
        [
            "cfg:900:form:limits.kicks",
            "cfg:900:form:limits.mutes",
            "cfg:900:form:limits.bans",
            "cfg:900:toggle:approval.kick",
            "cfg:900:toggle:approval.ban",
            "cfg:900:toggle:approval.demote",
            "cfg:900:area:staff",
        ]
    );
}

#[test]
fn the_bridge_page_shows_the_account_the_connection_and_the_guild_on_their_own_lines() {
    let (mut core, now) = ranked_core_with(settings());
    open(&mut core, now);
    let page = core.handle(panel_press("area:bridge_topic", &[], "b1"), now);
    let text = super::panel::text(panel_of(&page));
    assert!(
        text.starts_with(
            "## 🌉\u{2002}Bridge\n\
            Bridge account **TIDEWATERRRRRRRR**\n\
            Connected to Hypixel\n\
            Guild **Quiet Harbor Lanterns**\n"
        ),
        "{text}"
    );
}

#[test]
fn the_bridge_page_shows_no_guild_once_the_account_is_outside_it() {
    let (mut core, now) = ranked_core_with(settings());
    core.handle(line(account_leaves::LEFT), now);
    open(&mut core, now);
    let page = core.handle(panel_press("area:bridge_topic", &[], "b1"), now);
    let text = super::panel::text(panel_of(&page));
    assert!(
        text.starts_with(
            "## 🌉\u{2002}Bridge\n\
            Bridge account **TIDEWATERRRRRRRR**\n\
            Connected to Hypixel\n\
            🔑\u{2002}API key: **set, checking it with Hypixel**\n\
            -# Set it with `HYBRIDGE__HYPIXEL__API_KEY` on the host, then restart. It never goes through Discord.\n"
        ),
        "{text}"
    );
}

// Emojis mark the topics, Link members, and every section that leads to a page, and the ↳ of a
// setting that belongs to a switch is no emoji. Every page has a divider under its title.
#[test]
fn only_topics_and_the_sections_that_open_a_page_have_emojis_and_every_title_has_a_divider_under_it()
 {
    let (mut core, now) = ranked_core_with(settings());
    open(&mut core, now);
    let topics = ["members_topic", "chat_topic", "staff", "bridge_topic"];
    let mut queue: Vec<String> = topics.iter().map(|topic| topic.to_string()).collect();
    let mut seen = Vec::new();
    while let Some(page) = queue.pop() {
        if seen.contains(&page) || page == "overview" {
            continue;
        }
        let shown = core.handle(panel_press(&format!("area:{page}"), &[], "b1"), now);
        let panel = panel_of(&shown);
        let Some(Block::Text(title)) = panel.blocks.first() else {
            panic!("{page} has no title: {:?}", panel.blocks);
        };
        assert!(
            matches!(panel.blocks.get(1), Some(Block::Divider { .. })),
            "{page}: {:?}",
            panel.blocks.get(1)
        );
        let first = title.strip_prefix("## ").unwrap().chars().next().unwrap();
        let marked = topics.contains(&page.as_str());
        assert_eq!(first.is_alphanumeric(), !marked, "{title}");
        let page_link = format!("cfg:{PANEL}:area:");
        for block in &panel.blocks {
            if let Block::Section { text, button } = block {
                let first = text
                    .trim_start_matches(['#', '*', ' ', '↳'])
                    .chars()
                    .next()
                    .unwrap();
                assert_eq!(
                    first.is_alphanumeric(),
                    !button.id.starts_with(&page_link),
                    "{page}: {text}"
                );
            }
        }
        queue.extend(linked_pages(panel));
        seen.push(page);
    }
}

#[test]
fn an_en_space_parts_each_topic_emoji_from_its_name() {
    let (mut core, now) = ranked_core_with(settings());
    let overview = super::panel::text(&open(&mut core, now));
    for section in [
        "### 👥\u{2002}Members\n",
        "### 🗨️\u{2002}Chat\n",
        "### 👮\u{2002}Staff\n",
        "### 🌉\u{2002}Bridge\n",
    ] {
        assert!(overview.contains(section), "{section}\n{overview}");
    }
    for (topic, title) in [
        ("members_topic", "## 👥\u{2002}Members\n"),
        ("chat_topic", "## 🗨️\u{2002}Chat\n"),
        ("staff", "## 👮\u{2002}Staff\n"),
        ("bridge_topic", "## 🌉\u{2002}Bridge\n"),
    ] {
        let page = core.handle(panel_press(&format!("area:{topic}"), &[], "b1"), now);
        let text = super::panel::text(panel_of(&page));
        assert!(text.starts_with(title), "{text}");
    }
}

#[test]
fn the_topic_sections_name_their_pages_in_a_few_words() {
    let (mut core, now) = ranked_core_with(settings());
    let overview = super::panel::text(&open(&mut core, now));
    for section in [
        "### 👥\u{2002}Members\n-# Joining, bans, purge, ranks, roles\n",
        "### 🗨️\u{2002}Chat\n-# Channels, messages, chat look, MOTD, news\n",
    ] {
        assert!(overview.contains(section), "{section}\n{overview}");
    }
}

#[test]
fn the_messages_page_has_its_section_under_chat_and_its_own_title() {
    let (mut core, now) = ranked_core_with(settings());
    open(&mut core, now);
    let chat = core.handle(panel_press("area:chat_topic", &[], "b1"), now);
    let chat = super::panel::text(panel_of(&chat));
    assert!(
        chat.contains("\n### 📨\u{2002}Messages\n-# Links Pridge · Filtered 0 words\n"),
        "{chat}"
    );
    assert!(
        chat.contains(
            "\n### ⌨️\u{2002}Commands\n-# Prefix `!` · In the game on · Fun on · Auction prices on · Networth on · Coleweight off · Soopy off\n"
        ),
        "{chat}"
    );
    assert!(
        chat.contains(
            "\n### 🎨\u{2002}Chat look\n-# Look card · Hypixel rank off · Guild rank off\n"
        ),
        "{chat}"
    );
    let page = core.handle(
        super::panel::member_press("open:messages", &[], &[ADMIN_ROLE], false, "t2"),
        now,
    );
    let text = super::panel::text(panel_of(&page));
    assert!(
        text.starts_with("## Messages\nHow chat goes between the game and Discord.\n"),
        "{text}"
    );
}

#[test]
fn the_commands_page_has_the_switch_for_commands_in_the_game_after_the_prefix() {
    let (mut core, now) = ranked_core_with(settings());
    open(&mut core, now);
    let page = core.handle(panel_press("area:commands", &[], "b1"), now);
    let text = super::panel::text(panel_of(&page));
    let prefix = text.find("**Command prefix**").expect("the prefix");
    let switch = text
        .find(
            "**Commands in the game**\n\
            Answers commands in guild and officer chat. Link codes always work.",
        )
        .expect("the switch");
    assert!(prefix < switch, "{text}");
    let off = core.handle(panel_press("toggle:commands.in_game", &[], "b2"), now);
    assert_eq!(
        super::setting_entries::audits(&off),
        ["Commands in the game · Chat › Commands\n**Before:** on\n**After:** off"]
    );
}

#[test]
fn the_bridge_section_shows_the_account_and_the_api_key() {
    let (mut core, now) = ranked_core_with(settings());
    let overview = open(&mut core, now);
    let bridge: Vec<&str> = overview
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Section { text, .. } if text.starts_with("### 🌉") => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        bridge,
        [
            "### 🌉\u{2002}Bridge\n-# Account: **TIDEWATERRRRRRRR** · API key: set, checking it with Hypixel"
        ]
    );
}

#[test]
fn without_a_notification_channel_the_chat_topic_names_the_guild_channel() {
    let (mut core, now) = ready_core_with(settings().with_notification_channel(None));
    open(&mut core, now);
    let chat = super::panel::text(panel_of(
        &core.handle(panel_press("area:chat_topic", &[], "b1"), now),
    ));
    assert!(chat.contains(" · Notifications <#42>"), "{chat}");
}

#[test]
fn one_filtered_word_shows_as_one_word_under_chat() {
    let (mut core, now) = ranked_core_with(settings().with_filtered_words(vec!["secret".into()]));
    open(&mut core, now);
    let chat = super::panel::text(panel_of(
        &core.handle(panel_press("area:chat_topic", &[], "b1"), now),
    ));
    assert!(chat.contains(" · Filtered 1 word\n"), "{chat}");
}
