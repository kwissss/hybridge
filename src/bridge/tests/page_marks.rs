use super::marks::{MARKS, list_known, list_marks};
use super::panel::{open, panel_of, panel_press, text};
use super::*;

pub(super) const PAGE_MARKS: [(&str, u64); 22] = [
    ("page_members", 7_000_017),
    ("page_chat", 7_000_018),
    ("page_staff", 7_000_019),
    ("page_bridge", 7_000_020),
    ("page_member_list", 7_000_021),
    ("page_joining", 7_000_022),
    ("page_bans", 7_000_023),
    ("page_purge", 7_000_024),
    ("page_auto_ranks", 7_000_025),
    ("page_role_sync", 7_000_026),
    ("page_rank_roles", 7_000_027),
    ("page_nicknames", 7_000_028),
    ("page_access", 7_000_029),
    ("page_permissions", 7_000_030),
    ("page_limits", 7_000_031),
    ("page_channels", 7_000_032),
    ("page_messages", 7_000_033),
    ("page_chat_look", 7_000_034),
    ("page_notifications", 7_000_035),
    ("page_motd", 7_000_036),
    ("page_news", 7_000_037),
    ("page_hypixel", 7_000_038),
];

fn page_text(core: &mut Core, page: &str, now: Instant) -> String {
    text(panel_of(&core.handle(
        panel_press(&format!("area:{page}"), &[], "b1"),
        now,
    )))
}

#[test]
fn the_page_marks_that_the_app_lacks_are_uploaded_at_the_start() {
    let mut core = core_from(settings());
    let actions = list_known(&mut core, &MARKS, Instant::now());
    let uploads: Vec<&Action> = actions
        .iter()
        .filter(|action| matches!(action, Action::UploadMark { .. }))
        .collect();
    let lacking = [
        Mark::PageMembers,
        Mark::PageChat,
        Mark::PageStaff,
        Mark::PageBridge,
        Mark::PageMemberList,
        Mark::PageJoining,
        Mark::PageBans,
        Mark::PagePurge,
        Mark::PageAutoRanks,
        Mark::PageRoleSync,
        Mark::PageRankRoles,
        Mark::PageNicknames,
        Mark::PageAccess,
        Mark::PagePermissions,
        Mark::PageLimits,
        Mark::PageChannels,
        Mark::PageMessages,
        Mark::PageChatLook,
        Mark::PageNotifications,
        Mark::PageMotd,
        Mark::PageNews,
        Mark::PageHypixel,
    ]
    .map(|mark| Action::UploadMark {
        mark,
        replaces: None,
    });
    assert_eq!(uploads, lacking.iter().collect::<Vec<_>>());
}

#[test]
fn the_overview_and_the_topic_titles_show_the_page_marks() {
    let (mut core, now) = ranked_core_with(settings());
    list_marks(&mut core, now);
    let overview = text(&open(&mut core, now));
    for section in [
        "### <:page_members:7000017>\u{2002}Members\n",
        "### <:page_chat:7000018>\u{2002}Chat\n",
        "### <:page_staff:7000019>\u{2002}Staff\n",
        "### <:page_bridge:7000020>\u{2002}Bridge\n",
    ] {
        assert!(overview.contains(section), "{section}\n{overview}");
    }
    for (topic, title) in [
        (
            "members_topic",
            "## <:page_members:7000017>\u{2002}Members\n",
        ),
        ("chat_topic", "## <:page_chat:7000018>\u{2002}Chat\n"),
        ("staff", "## <:page_staff:7000019>\u{2002}Staff\n"),
        ("bridge_topic", "## <:page_bridge:7000020>\u{2002}Bridge\n"),
    ] {
        let shown = page_text(&mut core, topic, now);
        assert!(shown.starts_with(title), "{shown}");
    }
}

#[test]
fn each_section_that_opens_a_page_shows_the_pages_mark() {
    let (mut core, now) = ranked_core_with(settings());
    list_marks(&mut core, now);
    open(&mut core, now);
    let sections = [
        (
            "members_topic",
            &[
                "\n### <:page_member_list:7000021> Member list\n",
                "\n### <:page_joining:7000022> Joining\n",
                "\n### <:page_bans:7000023> Bans\n",
                "\n### <:page_purge:7000024> Purge\n",
                "\n### <:page_auto_ranks:7000025> Automatic ranks\n",
                "\n### <:page_role_sync:7000026> Role sync\n",
            ][..],
        ),
        (
            "roles",
            &[
                "\n<:page_rank_roles:7000027> **Rank roles**\n",
                "\n<:page_nicknames:7000028> **Nicknames**\n",
            ],
        ),
        (
            "staff",
            &[
                "\n### <:page_access:7000029> Access\n",
                "\n### <:page_permissions:7000030> Command permissions\n",
                "\n### <:page_limits:7000031> Limits\n",
            ],
        ),
        (
            "access",
            &["\n<:page_permissions:7000030> **Command permissions**\n"],
        ),
        (
            "chat_topic",
            &[
                "\n### <:page_channels:7000032> Channels\n",
                "\n### <:page_messages:7000033> Messages\n",
                "\n### <:page_chat_look:7000034> Chat look\n",
                "\n### <:page_notifications:7000035> Guild notifications\n",
                "\n### <:page_motd:7000036> MOTD\n",
                "\n### <:page_news:7000037> Hypixel news\n",
            ],
        ),
        (
            "bridge_topic",
            &["\n<:page_hypixel:7000038> API key: **set, checking it with Hypixel**\n"],
        ),
    ];
    for (page, expected) in sections {
        let shown = page_text(&mut core, page, now);
        for section in expected {
            assert!(shown.contains(section), "{section}\n{shown}");
        }
    }
}

#[test]
fn every_section_that_opens_a_page_starts_with_that_pages_mark() {
    let (mut core, now) = ranked_core_with(settings());
    list_marks(&mut core, now);
    let page_marks = [
        ("members_topic", "page_members"),
        ("chat_topic", "page_chat"),
        ("staff", "page_staff"),
        ("bridge_topic", "page_bridge"),
        ("members", "page_member_list"),
        ("link_members", "link"),
        ("joining", "page_joining"),
        ("bans", "page_bans"),
        ("purge", "page_purge"),
        ("auto_ranks", "page_auto_ranks"),
        ("roles", "page_role_sync"),
        ("rank_roles", "page_rank_roles"),
        ("nicknames", "page_nicknames"),
        ("access", "page_access"),
        ("permissions", "page_permissions"),
        ("limits", "page_limits"),
        ("channels", "page_channels"),
        ("messages", "page_messages"),
        ("chat_look", "page_chat_look"),
        ("notifications", "page_notifications"),
        ("motd", "page_motd"),
        ("news", "page_news"),
    ];
    let mut panels = vec![open(&mut core, now)];
    for (page, _) in page_marks {
        panels.push(
            panel_of(&core.handle(panel_press(&format!("area:{page}"), &[], "b1"), now)).clone(),
        );
    }
    let area_id = format!("cfg:{}:area:", super::panel::PANEL);
    let mut opened = Vec::new();
    for block in panels.iter().flat_map(|panel| &panel.blocks) {
        let Block::Section { text, button } = block else {
            continue;
        };
        let Some(page) = button.id.strip_prefix(&area_id) else {
            continue;
        };
        let (_, mark) = page_marks
            .iter()
            .find(|(name, _)| *name == page)
            .unwrap_or_else(|| panic!("no mark for {page}"));
        let (_, id) = [&MARKS[..], &PAGE_MARKS]
            .concat()
            .into_iter()
            .find(|(name, _)| name == mark)
            .unwrap();
        let title = text.strip_prefix("### ").unwrap_or(text);
        assert!(
            title.starts_with(&format!("<:{mark}:{id}>")),
            "{page}\n{text}"
        );
        opened.push(page.to_string());
    }
    for (page, _) in page_marks {
        assert!(
            opened.iter().any(|name| name == page),
            "no section opens {page}"
        );
    }
}
