use super::account_leaves::LEFT;
use super::expected_cards::card_text;
use super::feature_permissions::page;
use super::moderation::officer_slash;
use super::panel::open;
use super::panel_overview::{FOXES_LIST, header};
use super::*;

const READ: &str = "g info";
const BOUNDARY: &str = "-----------------------------------------------------";

// A /g info captured on 2026-12-19 in another guild, one chat line each, with a made-up guild
// and player.
const INFO: [&str; 19] = [
    BOUNDARY,
    "                       Lunar Foxes",
    "",
    "Created: 2025-03-27 18:14 GMT",
    "Members: 56/125",
    "Description: not set",
    "MOTD last edited by Steve at 2026-06-10 07:01 GMT",
    "",
    "Guild Exp: 141,399,916",
    "Guild Level: 54 (47% to Level 55)",
    "",
    "    Today:           208648 Guild Experience",
    "    Dec 18 2026:   214556 Guild Experience",
    "    Dec 17 2026:   213308 Guild Experience",
    "    Dec 16 2026:   206865 Guild Experience",
    "    Dec 15 2026:   209171 Guild Experience",
    "    Dec 14 2026:   211291 Guild Experience",
    "    Dec 13 2026:   234175 Guild Experience",
    BOUNDARY,
];

const LISTED: &str = "## Lunar Foxes\n-# Hybridge settings · 75/125 members · 16 online";
// 2025-03-27 18:14 UTC is 1743099240, by `date -u -d '2025-03-27 18:14' +%s`.
const INFORMED: &str = "## Lunar Foxes\n-# Hybridge settings · Level 54 · 75/125 members · 16 online · since <t:1743099240:D>";

fn reads(sent: &[Action]) -> bool {
    sent.contains(&Action::SendInGame(READ.into()))
}

fn answer(core: &mut Core, events: Vec<Event>, now: Instant) -> Vec<Action> {
    let answered = events
        .into_iter()
        .flat_map(|event| core.handle(event, now))
        .collect();
    without_ends(answered)
}

// The member list showed the account in Lunar Foxes, and the guild info went out after the
// read of its permissions, which listed them all.
fn listed() -> (Core, Instant) {
    let (mut core, now) = ready_core();
    let listed = answer(&mut core, FOXES_LIST.map(line).into(), now);
    let sent = sends_over_time(&mut core, listed, now);
    assert!(reads(&sent), "{sent:?}");
    let later = now + Duration::from_secs(6);
    core.handle(all_permissions_packet(), later);
    (core, later)
}

// The online line coming back shows that the account can speak, not that it is in a guild.
#[test]
fn the_bridge_reads_the_guild_info_once_the_member_list_shows_it_in_a_guild() {
    let (mut core, now) = connected_core();
    let mut actions = core.handle(account_login("KRISTIAAAAAAAAAN"), now);
    actions.extend(core.handle(line(ONLINE_LINE_BACK), now));
    assert!(!reads(&sends_over_time(&mut core, actions, now)));
    listed();
}

#[test]
fn the_bridge_reads_no_guild_info_outside_a_guild() {
    let (mut core, now) = ready_core();
    let refused = core.handle(line("You must be in a guild to use this command!"), now);
    let sent = sends_over_time(&mut core, refused, now);
    assert!(!reads(&sent), "{sent:?}");
    assert_eq!(header(&open(&mut core, now)).0, "## Hybridge settings");
}

#[test]
fn an_open_overview_adds_the_guilds_level_and_age_from_the_guild_info() {
    let rows = [
        ("captured shape: one packet per line", INFO.map(line).into()),
        ("captured shape: one packet", vec![line(&INFO.join("\n"))]),
    ];
    for (label, events) in rows {
        let (mut core, now) = listed();
        assert_eq!(header(&open(&mut core, now)).0, LISTED, "{label}");
        let answered = answer(&mut core, events, now);
        let [Action::EditPanel { panel, .. }] = answered.as_slice() else {
            panic!("{label}: {answered:?}");
        };
        assert_eq!(header(panel).0, INFORMED, "{label}");
        core.handle(line(LEFT), now);
        assert_eq!(
            header(&open(&mut core, now)).0,
            "## Hybridge settings",
            "{label}"
        );
    }
}

#[test]
fn the_bridge_reads_the_guild_info_again_after_its_own_join() {
    let (mut core, now) = listed();
    answer(&mut core, INFO.map(line).into(), now);
    core.handle(line(LEFT), now);
    let joined = core.handle(line(ACCOUNT_JOINED), now);
    sends_over_time(&mut core, joined, now);
    let later = now + Duration::from_secs(6);
    let listed = answer(&mut core, FOXES_LIST.map(line).into(), later);
    assert!(reads(&sends_over_time(&mut core, listed, later)));
}

// The guild that the account left is not the one it joined, so none of its facts show after the
// join, and the overview, the Bridge page, and /leave all name the new guild.
#[test]
fn after_a_join_the_overview_the_bridge_page_and_leave_name_only_the_new_guild() {
    let (mut core, now) = listed();
    answer(&mut core, INFO.map(line).into(), now);
    core.handle(line(LEFT), now);
    let joined = core.handle(you_joined(), now);
    sends_over_time(&mut core, joined, now);
    let later = now + Duration::from_secs(6);
    let list = FOXES_LIST.map(|text| line(&text.replace("Lunar Foxes", "MyGuild")));
    answer(&mut core, list.into(), later);
    assert_eq!(
        header(&open(&mut core, later)).0,
        "## MyGuild\n-# Hybridge settings · 75/125 members · 16 online"
    );
    let bridge = page(&mut core, "bridge_topic", later);
    assert!(bridge.contains("\nGuild **MyGuild**"), "{bridge}");
    let mut leave = officer_slash("leave", &[], "t2");
    if let Event::SlashCommand(slash) = &mut leave {
        slash.roles = vec![NonZeroU64::new(ADMIN_ROLE).unwrap()];
    }
    let asked = core.handle(leave, later);
    assert!(
        matches!(asked.as_slice(), [Action::Respond { response: Response::PrivateCard(card), .. }] if card_text(card).contains("MyGuild")),
        "{asked:?}"
    );
}
