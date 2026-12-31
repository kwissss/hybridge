use super::marks::{MARKS, list_known, list_marks};
use super::panel::{open, panel_of, panel_press, text};
use super::*;

pub(super) const PAGE_MARKS: [(&str, u64); 25] = [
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
    ("page_commands", 7_000_040),
    ("page_competitions", 7_000_041),
    ("page_chips", 7_000_042),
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
        Mark::PageCompetitions,
        Mark::PageRoleSync,
        Mark::PageRankRoles,
        Mark::PageNicknames,
        Mark::PageAccess,
        Mark::PagePermissions,
        Mark::PageLimits,
        Mark::PageChannels,
        Mark::PageMessages,
        Mark::PageCommands,
        Mark::PageChips,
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
                "\n### <:page_member_list:7000021>\u{2002}Member list\n",
                "\n### <:page_joining:7000022>\u{2002}Joining\n",
                "\n### <:page_bans:7000023>\u{2002}Bans\n",
                "\n### <:page_purge:7000024>\u{2002}Purge\n",
                "\n### <:page_auto_ranks:7000025>\u{2002}Automatic ranks\n",
                "\n### <:page_competitions:7000041>\u{2002}Competitions\n",
                "\n### <:page_role_sync:7000026>\u{2002}Role sync\n",
            ][..],
        ),
        (
            "roles",
            &[
                "\n<:page_rank_roles:7000027>\u{2002}**Rank roles**\n",
                "\n<:page_nicknames:7000028>\u{2002}**Nicknames**\n",
            ],
        ),
        (
            "staff",
            &[
                "\n### <:page_access:7000029>\u{2002}Access\n",
                "\n### <:page_permissions:7000030>\u{2002}Command permissions\n",
                "\n### <:page_limits:7000031>\u{2002}Limits\n",
            ],
        ),
        (
            "access",
            &["\n<:page_permissions:7000030>\u{2002}**Command permissions**\n"],
        ),
        (
            "chat_topic",
            &[
                "\n### <:page_channels:7000032>\u{2002}Channels\n",
                "\n### <:page_messages:7000033>\u{2002}Messages\n",
                "\n### <:page_chat_look:7000034>\u{2002}Chat look\n",
                "\n### <:page_notifications:7000035>\u{2002}Guild notifications\n",
                "\n### <:page_motd:7000036>\u{2002}MOTD\n",
                "\n### <:page_news:7000037>\u{2002}Hypixel news\n",
            ],
        ),
        (
            "bridge_topic",
            &["\n<:page_hypixel:7000038>\u{2002}API key: **set, checking it with Hypixel**\n"],
        ),
    ];
    for (page, expected) in sections {
        let shown = page_text(&mut core, page, now);
        for section in expected {
            assert!(shown.contains(section), "{section}\n{shown}");
        }
    }
}

// Walks the panel from the overview through each section that opens a page, so a page that opens
// from a section missing here fails.
#[test]
fn every_section_that_opens_a_page_starts_with_the_pages_mark_and_name() {
    let (mut core, now) = ranked_core_with(settings());
    list_marks(&mut core, now);
    let starts: [(&str, &[(&str, &str)]); 6] = [
        (
            "overview",
            &[
                (
                    "members_topic",
                    "### <:page_members:7000017>\u{2002}Members\n",
                ),
                ("chat_topic", "### <:page_chat:7000018>\u{2002}Chat\n"),
                ("staff", "### <:page_staff:7000019>\u{2002}Staff\n"),
                ("bridge_topic", "### <:page_bridge:7000020>\u{2002}Bridge\n"),
            ],
        ),
        (
            "members_topic",
            &[
                (
                    "members",
                    "### <:page_member_list:7000021>\u{2002}Member list\n",
                ),
                ("link_members", "### <:link:7000011>\u{2002}Link members\n"),
                ("joining", "### <:page_joining:7000022>\u{2002}Joining\n"),
                ("bans", "### <:page_bans:7000023>\u{2002}Bans\n"),
                ("purge", "### <:page_purge:7000024>\u{2002}Purge\n"),
                (
                    "auto_ranks",
                    "### <:page_auto_ranks:7000025>\u{2002}Automatic ranks\n",
                ),
                (
                    "competitions",
                    "### <:page_competitions:7000041>\u{2002}Competitions\n",
                ),
                ("roles", "### <:page_role_sync:7000026>\u{2002}Role sync\n"),
            ],
        ),
        (
            "roles",
            &[
                (
                    "rank_roles",
                    "<:page_rank_roles:7000027>\u{2002}**Rank roles**\n",
                ),
                (
                    "nicknames",
                    "<:page_nicknames:7000028>\u{2002}**Nicknames**\n",
                ),
            ],
        ),
        (
            "staff",
            &[
                ("access", "### <:page_access:7000029>\u{2002}Access\n"),
                (
                    "permissions",
                    "### <:page_permissions:7000030>\u{2002}Command permissions\n",
                ),
                ("limits", "### <:page_limits:7000031>\u{2002}Limits\n"),
            ],
        ),
        (
            "access",
            &[(
                "permissions",
                "<:page_permissions:7000030>\u{2002}**Command permissions**\n",
            )],
        ),
        (
            "chat_topic",
            &[
                ("channels", "### <:page_channels:7000032>\u{2002}Channels\n"),
                ("messages", "### <:page_messages:7000033>\u{2002}Messages\n"),
                ("commands", "### <:page_commands:7000040>\u{2002}Commands\n"),
                ("chips", "### <:page_chips:7000042>\u{2002}Chips\n"),
                (
                    "chat_look",
                    "### <:page_chat_look:7000034>\u{2002}Chat look\n",
                ),
                (
                    "notifications",
                    "### <:page_notifications:7000035>\u{2002}Guild notifications\n",
                ),
                ("motd", "### <:page_motd:7000036>\u{2002}MOTD\n"),
                ("news", "### <:page_news:7000037>\u{2002}Hypixel news\n"),
            ],
        ),
    ];
    let area_id = format!("cfg:{}:area:", super::panel::PANEL);
    let mut to_visit = vec![("overview".to_string(), open(&mut core, now))];
    let mut visited = vec!["overview".to_string()];
    let mut found = Vec::new();
    while let Some((page, panel)) = to_visit.pop() {
        for block in &panel.blocks {
            let Block::Section { text, button } = block else {
                continue;
            };
            let Some(opened) = button.id.strip_prefix(&area_id) else {
                continue;
            };
            let start = starts
                .iter()
                .filter(|(on, _)| *on == page)
                .flat_map(|(_, sections)| sections.iter())
                .find(|(opens, _)| *opens == opened)
                .map(|(_, start)| start);
            let Some(start) = start else {
                panic!("no start is written for the section on {page} that opens {opened}");
            };
            assert!(text.starts_with(start), "{start}\n{text}");
            found.push(format!("{page} {opened}"));
            if !visited.iter().any(|seen| seen == opened) {
                visited.push(opened.to_string());
                let shown = core.handle(panel_press(&format!("area:{opened}"), &[], "b1"), now);
                to_visit.push((opened.to_string(), panel_of(&shown).clone()));
            }
        }
    }
    for (on, sections) in starts {
        for (opens, _) in sections {
            assert!(
                found.contains(&format!("{on} {opens}")),
                "no section on {on} opens {opens}"
            );
        }
    }
}
