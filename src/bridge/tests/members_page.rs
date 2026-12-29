use super::joining_page::private_text;
use super::panel::{PANEL, labels, member_press, panel_of, panel_press, text, values};
use super::player_links::{MOJANG_STEVE, link};
use super::setting_entries::audits;
use super::*;

const LIST_START: [&str; 3] = [
    "-----------------------------------------------------",
    "Guild Name: Quiet Harbor Lanterns",
    "",
];
const LIST_END: &str = "-----------------------------------------------------";

// A line of the member list, whose dot is green for an online member and red for the others.
// The texts follow the captured /g members output, where an online member's dot is §a (green)
// and the others' §c (red), as captured from a real guild on 2026-12-19.
pub(super) fn listed(text: &str, online: &[bool]) -> Event {
    let mut colors = vec![(0, 0xFFFFFF)];
    for ((at, _), &on) in text.match_indices('●').zip(online) {
        colors.push((at, if on { 0x55FF55 } else { 0xFF5555 }));
        colors.push((at + '●'.len_utf8(), 0xFFFFFF));
    }
    Event::ChatLine(ChatText {
        text: text.into(),
        colors,
        sender: None,
    })
}

pub(super) fn officer_opens(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(
        member_press("open:members", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    )
}

pub(super) fn officer_presses(core: &mut Core, control: &str, now: Instant) -> Vec<Action> {
    core.handle(
        member_press(
            &format!("cfg:{PANEL}:{control}"),
            &[],
            &[OFFICER_ROLE],
            false,
            "b1",
        ),
        now,
    )
}

pub(super) fn feed(core: &mut Core, events: Vec<Event>, now: Instant) -> Vec<Action> {
    events
        .into_iter()
        .flat_map(|event| core.handle(event, now))
        .collect()
}

// The counts at the end follow the dots in the rows, as Hypixel's do.
pub(super) fn list_of(rows: Vec<Event>) -> Vec<Event> {
    let (mut total, mut online) = (0, 0);
    for row in &rows {
        if let Event::ChatLine(chat) = row {
            total += chat.text.matches('●').count();
            online += (chat.colors.iter())
                .filter(|(_, color)| *color == 0x55FF55)
                .count();
        }
    }
    let end = [
        format!("Total Members: {total}"),
        format!("Online Members: {online}"),
        LIST_END.into(),
    ];
    LIST_START
        .iter()
        .map(|text| line(text))
        .chain(rows)
        .chain(end.iter().map(|text| line(text)))
        .collect()
}

pub(super) fn four_members() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(""),
        line("                             -- Officer --"),
        listed("[VIP] Steve ●  ", &[true]),
        line(""),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  ", &[false, false]),
    ])
}

pub(super) fn edited(actions: &[Action]) -> String {
    let panels: Vec<&Panel> = actions
        .iter()
        .filter_map(|action| match action {
            Action::EditPanel { panel, .. } => Some(panel),
            _ => None,
        })
        .collect();
    let [panel] = panels.as_slice() else {
        panic!("{actions:?}");
    };
    text(panel)
}

// The lines of a member list in one packet, as Hypixel sends a framed answer at times.
fn in_one_packet(events: Vec<Event>) -> Event {
    let mut packet = ChatText {
        text: String::new(),
        colors: Vec::new(),
        sender: None,
    };
    for (index, event) in events.into_iter().enumerate() {
        let Event::ChatLine(line) = event else {
            panic!("only chat lines");
        };
        if index > 0 {
            packet.text.push('\n');
        }
        let at = packet.text.len();
        packet.colors.extend(
            line.colors
                .iter()
                .map(|&(offset, color)| (at + offset, color)),
        );
        packet.text.push_str(&line.text);
    }
    Event::ChatLine(packet)
}

#[test]
fn an_officer_opens_the_page_and_it_lists_the_members_by_rank() {
    for (label, list) in [
        ("one packet per line", four_members()),
        ("one packet", vec![in_one_packet(four_members())]),
    ] {
        lists_the_members_by_rank(label, list);
    }
}

fn lists_the_members_by_rank(label: &str, list: Vec<Event>) {
    let (mut core, now) = connected_core_with((settings().with_lookups(false), {
        let alex = seen_members(&[(ALEX, "Alex", 1_690_000_000)]);
        Kept {
            links: vec![link(7, "Steve")],
            player_names: [
                super::player_links::directory_knows(&["Steve"]),
                alex.player_names,
            ]
            .concat(),
            last_seen: alex.last_seen,
            ..Kept::default()
        }
    }));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let opened = officer_opens(&mut core, now);
    let shown = text(panel_of(&opened));
    assert!(
        shown.contains("Reading the member list from Hypixel…"),
        "{shown}"
    );
    let later = now + Duration::from_secs(6);
    let shown = edited(&feed(&mut core, list, later));
    assert_eq!(
        shown,
        "## Member list\n**Sort by**\n4 members · 2 online now\n\
         **Guild Master**\n\
         🟢 TIDEWATERRRRRRRR\n\
         **Officer**\n\
         🟢 Steve · <@7>\n\
         **Member**\n\
         ⚫ Alex · seen <t:1690000000:R>\n\
         ⚫ Bob",
        "{label}"
    );
}

fn last_seen_saves(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::Save(Part::LastSeen(_))))
        .collect()
}

#[test]
fn online_dots_in_the_member_list_set_the_last_seen_times_in_one_save() {
    let (mut core, later) = core_with_rows(&[(ALEX, "Alex", 1_690_000_000)]);
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP] Steve ●  [MVP+] Alex ●  Bob ●  ", &[true, true, true]),
    ]);
    let actions = feed(&mut core, list, later);
    // The online dots wait for the names that the directory does not know.
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidsOfNames(vec![
            "bob".into(),
            "steve".into()
        ]))),
        "{actions:?}"
    );
    assert_eq!(last_seen_saves(actions), []);
    let steve = fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
    assert_eq!(last_seen_saves(core.handle(steve, later)), []);
    let bob = fetched(
        Fetch::UuidOfName("bob".into()),
        r#"{"id":"b0bb0bb0bb0bb0bb0bb0bb0bb0bb0bb0","name":"Bob"}"#,
    );
    let at = |uuid| Seen {
        uuid,
        at: std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_008),
    };
    assert_eq!(
        last_seen_saves(core.handle(bob, later)),
        [Action::Save(Part::LastSeen(RowChanges {
            written: vec![at(STEVE), at(ALEX), at(BOB)],
            removed: Vec::new(),
        }))]
    );
}

#[test]
fn a_chat_line_shows_its_author_online() {
    let (mut core, later) = core_with_rows(&[(STEVE, "Steve", 1_690_000_000)]);
    feed(&mut core, steve_offline(), later);
    let actions = core.handle(line("Guild > [VIP] Steve [Member]: hi"), later);
    assert_eq!(last_seen_saves(actions), []);
    let shown = text(panel_of(&officer_presses(&mut core, "members:prev", later)));
    assert!(shown.contains("🟢 Steve"), "{shown}");
}

#[test]
fn a_logout_after_the_list_shows_the_time_in_place_of_online_now() {
    let (mut core, now) = ready_core();
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, four_members(), later);
    core.handle(line("Guild > Steve left."), later);
    core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        later,
    );
    let shown = text(panel_of(&officer_presses(&mut core, "members:prev", later)));
    assert!(
        shown.contains("1 online now") && shown.contains("⚫ Steve · seen <t:1700000008:R>"),
        "{shown}"
    );
}

pub(super) fn core_with_rows(rows: &[(PlayerUuid, &str, u64)]) -> (Core, Instant) {
    let (mut core, now) = connected_core_with(seen_members(rows));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    (core, now + Duration::from_secs(6))
}

// The bridge account and Steve, who is offline.
pub(super) fn steve_offline() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP] Steve ●  ", &[false]),
    ])
}

#[test]
fn a_member_who_changed_their_name_keeps_their_time() {
    let (mut core, later) = core_with_rows(&[(STEVE, "OldSteve", 1_690_000_000)]);
    let actions = feed(&mut core, steve_offline(), later);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{actions:?}"
    );
    let actions = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        later + Duration::from_secs(2),
    );
    let shown = edited(&actions);
    assert!(
        shown.contains("⚫ Steve · seen <t:1690000000:R>"),
        "{shown}"
    );
}

#[test]
fn a_member_list_drops_the_rows_of_members_who_left() {
    let gone = player_uuid("0123456789abcdef0123456789abcdef");
    let (mut core, later) = core_with_rows(&[(gone, "Gone", 1_690_000_000)]);
    let actions = feed(&mut core, steve_offline(), later);
    assert_eq!(
        last_seen_saves(actions),
        [],
        "Steve may be Gone under a new name"
    );
    let actions = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        later,
    );
    assert_eq!(
        last_seen_saves(actions),
        [Action::Save(Part::LastSeen(RowChanges {
            written: Vec::new(),
            removed: vec![gone],
        }))]
    );
}

// Written by hand in the guild endpoint's shape: each member's UUID, join time in milliseconds,
// and guild experience by day for 7 days. The guild's ranks, without the Guild Master, were
// captured from the guild endpoint on 2026-12-19.
pub(super) const HYPIXEL_GUILD: &str = include_str!("fixtures/hypixel_guild.json");
pub(super) const BRIDGE_ACCOUNT: PlayerUuid = player_uuid("4e2d8f3a9b1c4d5e8f7a6b5c4d3e2f1a");

pub(super) fn fetches(actions: &[Action]) -> Vec<&Fetch> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Fetch(fetch) => Some(fetch),
            _ => None,
        })
        .collect()
}

// The bridge account, Steve, and Bob, who are both offline. Only Steve has a last seen row.
pub(super) fn steve_and_bob_offline() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP] Steve ●  Bob ●  ", &[false, false]),
    ])
}

// An officer looks at Steve's card, which reads the guild data, and this answer comes. The actions
// are those of the answer.
pub(super) fn card_reads_guild(core: &mut Core, answer: Event, now: Instant) -> Vec<Action> {
    officer_opens(core, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    let card = super::member_card::picks(core, STEVE.as_str(), now);
    assert_eq!(fetches(&card), [&Fetch::Guild(BRIDGE_ACCOUNT)], "{card:?}");
    core.handle(answer, now)
}

// The page is open and the member list came. An officer looked at Steve's card and went back to
// the list, so the guild answer is on its way.
pub(super) fn opened_with_key() -> (Core, Instant) {
    let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "Steve", 1_690_000_000)]));
    let opened = officer_opens(&mut core, now);
    assert_eq!(fetches(&opened), [&Fetch::KeyCheck], "{opened:?}");
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let listed = feed(&mut core, steve_and_bob_offline(), later);
    // Steve's last seen row gives his UUID, so only Bob's name asks Mojang.
    assert_eq!(fetches(&listed), [&Fetch::UuidOfName("bob".into())]);
    let card = super::member_card::picks(&mut core, STEVE.as_str(), later);
    assert_eq!(fetches(&card), [&Fetch::Guild(BRIDGE_ACCOUNT)], "{card:?}");
    officer_presses(&mut core, "members:back", later);
    (core, later)
}

#[test]
fn a_member_with_an_inactivity_notice_shows_as_away_until_its_end() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(7, "Steve")],
        player_names: super::player_links::directory_knows(&["Steve"]),
        inactivity_notices: vec![InactivityNotice {
            member: NonZeroU64::new(7).unwrap(),
            reason: "vacation".into(),
            until: std::time::UNIX_EPOCH + Duration::from_secs(1_701_209_600),
        }],
        ..Kept::default()
    });
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let shown = edited(&feed(
        &mut core,
        four_members(),
        now + Duration::from_secs(6),
    ));
    assert!(
        shown.contains("🟢 Steve · <@7> · away until <t:1701209600:f>"),
        "{shown}"
    );
    assert!(shown.contains("⚫ Alex\n"), "{shown}");
}

#[test]
fn admins_change_the_longest_inactivity_notice_on_the_members_page() {
    let (mut core, now) = ready_core();
    let opened = officer_opens(&mut core, now);
    assert_eq!(labels(panel_of(&opened)), ["Back"]);
    let opened = core.handle(
        member_press("open:members", &[], &[ADMIN_ROLE], false, "t2"),
        now,
    );
    assert_eq!(
        values(panel_of(&opened)),
        [("Longest inactivity notice", "30d")]
    );
    let form = core.handle(panel_press("form:inactivity.max_duration", &[], "b1"), now);
    assert_eq!(
        form,
        [Action::PanelRespond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b1".into(),
            },
            response: PanelResponse::Form {
                id: format!("cfg:{PANEL}:text:inactivity.max_duration"),
                title: "Longest inactivity notice".into(),
                fields: vec![FormField {
                    label: "Duration, such as 30d or 2 weeks".into(),
                    value: "30d".into(),
                    long: false,
                    max_length: 32,
                    required: true,
                }],
            },
        }]
    );
    let refused = core.handle(
        panel_press("text:inactivity.max_duration", &["long"], "b2"),
        now,
    );
    assert_eq!(
        private_text(&refused),
        "Write the duration as numbers and units, for example 30m, 1h30m, 2 weeks, or 1 month."
    );
    let actions = core.handle(
        panel_press("text:inactivity.max_duration", &[" 2 weeks "], "b3"),
        now,
    );
    assert_eq!(
        audits(&actions),
        ["Longest inactivity notice · Members › Member list\n**Before:** 30d\n**After:** 14d"]
    );
    assert!(
        actions.iter().any(|action| matches!(
            action,
            Action::SaveSetting(change) if change.new.as_deref() == Some("14d")
        )),
        "{actions:?}"
    );
}

// The login's read of the member list and of the guild info answered: Steve is online, and Alex\n// is not.
fn listed_after_login() -> (Core, Instant) {
    let (mut core, now) = ready_core_with((
        settings().with_lookups(false),
        seen_members(&[
            (STEVE, "Steve", 1_690_000_000),
            (ALEX, "Alex", 1_690_000_000),
        ]),
    ));
    sends_over_time(&mut core, vec![], now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, four_members(), later);
    let settled = guild_info_answered(&mut core, later);
    (core, settled)
}

fn member_list_reads(actions: &[Action]) -> usize {
    actions
        .iter()
        .filter(|action| **action == Action::SendInGame("g members".into()))
        .count()
}

#[test]
fn the_page_shows_the_last_read_list_at_once() {
    let (mut core, listed) = listed_after_login();
    let shown = text(panel_of(&officer_opens(
        &mut core,
        listed + Duration::from_secs(30),
    )));
    assert!(
        shown.starts_with(
            "## Member list\n**Sort by**\n4 members · 2 online now\n\
             **Guild Master**\n\
             🟢 TIDEWATERRRRRRRR\n\
             **Officer**\n\
             🟢 Steve\n"
        ),
        "{shown}"
    );
}

#[test]
fn a_list_read_in_the_last_minute_is_not_read_again() {
    let (mut core, listed) = listed_after_login();
    let at = listed + Duration::from_secs(50);
    let opened = officer_opens(&mut core, at);
    let sent = sends_over_time(&mut core, opened, at);
    assert_eq!(member_list_reads(&sent), 0, "{sent:?}");
}

// Steve went offline and Alex came online since the login's read.
fn alex_online() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(""),
        line("                             -- Officer --"),
        listed("[VIP] Steve ●  ", &[false]),
        line(""),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  ", &[true, false]),
    ])
}

#[test]
fn an_old_list_shows_at_once_and_the_panel_redraws_with_the_new_read() {
    let (mut core, listed) = listed_after_login();
    let at = listed + Duration::from_secs(61);
    let opened = officer_opens(&mut core, at);
    assert!(text(panel_of(&opened)).contains("🟢 Steve\n"), "{opened:?}");
    let sent = sends_over_time(&mut core, opened, at);
    assert_eq!(member_list_reads(&sent), 1, "{sent:?}");
    let shown = edited(&feed(&mut core, alex_online(), at + Duration::from_secs(6)));
    assert!(
        shown.contains("⚫ Steve · seen") && shown.contains("🟢 Alex\n"),
        "{shown}"
    );
}

#[test]
fn a_burst_of_page_opens_sends_one_member_list_read() {
    let (mut core, listed) = listed_after_login();
    let at = listed + Duration::from_secs(61);
    let mut sent = Vec::new();
    for second in 0..3 {
        let now = at + Duration::from_secs(second);
        let topic = core.handle(
            member_press("open:members_topic", &[], &[OFFICER_ROLE], false, "t1"),
            now,
        );
        sent.extend(sends_over_time(&mut core, topic, now));
        let opened = officer_opens(&mut core, now);
        sent.extend(sends_over_time(&mut core, opened, now));
    }
    assert_eq!(member_list_reads(&sent), 1, "{sent:?}");
}

#[test]
fn opening_the_members_topic_reads_an_old_list() {
    for (age, reads) in [(30, 0), (61, 1)] {
        let (mut core, listed) = listed_after_login();
        let at = listed + Duration::from_secs(age);
        let topic = core.handle(
            member_press("open:members_topic", &[], &[OFFICER_ROLE], false, "t1"),
            at,
        );
        let sent = sends_over_time(&mut core, topic, at);
        assert_eq!(member_list_reads(&sent), reads, "{age}s: {sent:?}");
    }
}
