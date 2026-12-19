use super::auto_links::{MOJANG_STEVE, link};
use super::joining_page::private_text;
use super::panel::{PANEL, click, input, labels, panel_of, text, values};
use super::setting_entries::audits;
use super::*;

const LIST_START: [&str; 3] = [
    "-----------------------------------------------------",
    "Guild Name: TEST Guild Pls Ignore",
    "",
];
const LIST_END: [&str; 3] = [
    "Total Members: 4",
    "Online Members: 2",
    "-----------------------------------------------------",
];

// A line of the member list, whose dot is green for an online member and red for the others.
// The texts follow the captured /g members output. The dot colors are Minecraft's green and
// red, which no capture shows yet.
pub(super) fn listed(text: &str, online: &[bool]) -> Event {
    let mut colors = vec![(0, 0xFFFFFF)];
    for ((at, _), &on) in text.match_indices('●').zip(online) {
        colors.push((at, if on { 0x55FF55 } else { 0xFF5555 }));
        colors.push((at + '●'.len_utf8(), 0xFFFFFF));
    }
    Event::ChatLine(ChatText {
        text: text.into(),
        colors,
    })
}

pub(super) fn officer_opens(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(
        input("open:members", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    )
}

pub(super) fn officer_clicks(core: &mut Core, control: &str, now: Instant) -> Vec<Action> {
    core.handle(
        input(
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

pub(super) fn list_of(rows: Vec<Event>) -> Vec<Event> {
    LIST_START
        .iter()
        .map(|text| line(text))
        .chain(rows)
        .chain(LIST_END.iter().map(|text| line(text)))
        .collect()
}

pub(super) fn four_members() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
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

#[test]
fn an_officer_opens_the_page_and_it_lists_the_members_by_rank() {
    let (mut core, now) = connected_core_with((settings().with_lookups(false), {
        let alex = seen_members(&[(ALEX, "Alex", 1_690_000_000)]);
        Kept {
            links: vec![link(7, "Steve")],
            player_names: [
                super::auto_links::directory_knows(&["Steve"]),
                alex.player_names,
            ]
            .concat(),
            last_seen: alex.last_seen,
            ..Kept::default()
        }
    }));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("KRISTIAAAAAAAAAN"), now);
    let opened = officer_opens(&mut core, now);
    let shown = text(panel_of(&opened));
    assert!(
        shown.contains("Reading the member list from Hypixel…"),
        "{shown}"
    );
    let sent = sends_over_time(&mut core, opened, now);
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    let later = now + Duration::from_secs(6);
    let shown = edited(&feed(&mut core, four_members(), later));
    assert_eq!(
        shown,
        "## Member list\n4 members · 2 online now\n\
         **Guild Master**\n\
         🟢 **KRISTIAAAAAAAAAN** · online now\n\
         **Officer**\n\
         🟢 **Steve** · online now · <@7>\n\
         **Member**\n\
         ⚫ **Alex** · seen <t:1690000000:R>\n\
         ⚫ **Bob** · not seen yet"
    );
}

#[test]
fn online_dots_in_the_member_list_set_the_last_seen_time() {
    let (mut core, now) = ready_core_with(settings().with_lookups(false));
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let fetches: Vec<Action> = feed(&mut core, four_members(), later)
        .into_iter()
        .filter(|action| matches!(action, Action::Fetch(_)))
        .collect();
    // The member list asks Mojang for each name that the directory does not know, and Steve's
    // online dot waits for the same answer. The login named the bridge account.
    assert_eq!(
        fetches,
        ["alex", "bob", "steve"].map(|name| Action::Fetch(Fetch::UuidOfName(name.into())))
    );
    let saved: Vec<Action> = core
        .handle(
            fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
            later,
        )
        .into_iter()
        .filter(|action| matches!(action, Action::Save(Part::LastSeen(_))))
        .collect();
    assert_eq!(
        saved,
        [Action::Save(Part::LastSeen(vec![Seen {
            uuid: STEVE,
            at: std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_008),
        }]))]
    );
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
    let shown = text(panel_of(&officer_clicks(
        &mut core,
        "members:page:0",
        later,
    )));
    assert!(
        shown.contains("1 online now") && shown.contains("⚫ **Steve** · seen <t:1700000008:R>"),
        "{shown}"
    );
}

fn core_with_rows(rows: &[(PlayerUuid, &str, u64)]) -> (Core, Instant) {
    let (mut core, now) = connected_core_with(seen_members(rows));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("KRISTIAAAAAAAAAN"), now);
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    (core, now + Duration::from_secs(6))
}

// The bridge account and Steve, who is offline.
fn steve_offline() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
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
        shown.contains("⚫ **Steve** · seen <t:1690000000:R>"),
        "{shown}"
    );
}

#[test]
fn a_member_list_drops_the_rows_of_members_who_left() {
    let gone = player_uuid("0123456789abcdef0123456789abcdef");
    let (mut core, later) = core_with_rows(&[(gone, "Gone", 1_690_000_000)]);
    let actions = feed(&mut core, steve_offline(), later);
    assert!(
        !actions.contains(&Action::Save(Part::LastSeen(Vec::new()))),
        "Steve may be Gone under a new name: {actions:?}"
    );
    let actions = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        later,
    );
    assert!(
        actions.contains(&Action::Save(Part::LastSeen(Vec::new()))),
        "{actions:?}"
    );
}

// Written by hand in the shape of the guild endpoint, as Hypixel's own Java client reads it:
// each member's UUID, join time in milliseconds, and guild experience by day for 7 days.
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
fn steve_and_bob_offline() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP] Steve ●  Bob ●  ", &[false, false]),
    ])
}

// The page is open, the guild answer is on its way, and the member list came.
pub(super) fn opened_with_key() -> (Core, Instant) {
    let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "Steve", 1_690_000_000)]));
    let opened = officer_opens(&mut core, now);
    assert_eq!(
        fetches(&opened),
        [&Fetch::KeyCheck, &Fetch::Guild(BRIDGE_ACCOUNT)],
        "{opened:?}"
    );
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let listed = feed(&mut core, steve_and_bob_offline(), later);
    // Steve's last seen row gives his UUID, so only Bob's name asks Mojang.
    assert_eq!(fetches(&listed), [&Fetch::UuidOfName("bob".into())]);
    (core, later)
}

#[test]
fn with_a_key_the_page_shows_guild_experience_and_the_join_date() {
    let (mut core, later) = opened_with_key();
    // The member list edited the page, and the next edit can come 2 seconds later.
    let answer = core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD),
        later + Duration::from_secs(2),
    );
    assert_eq!(
        edited(&answer),
        "## Member list\n3 members · 1 online now\n\
         **Guild Master**\n\
         🟢 **KRISTIAAAAAAAAAN** · online now · 0 guild experience in 7 days · joined <t:1690000000:D>\n\
         **Member**\n\
         ⚫ **Bob** · not seen yet\n\
         ⚫ **Steve** · seen <t:1690000000:R> · 12,345 guild experience in 7 days · joined <t:1700000000:D>"
    );
}

#[test]
fn a_second_opening_within_an_hour_uses_the_cached_guild() {
    let (mut core, later) = opened_with_key();
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later);
    let again = later + Duration::from_secs(59 * 60);
    let opened = officer_opens(&mut core, again);
    assert_eq!(fetches(&opened), Vec::<&Fetch>::new());
    sends_over_time(&mut core, opened, again);
    let listed = feed(&mut core, steve_offline(), again + Duration::from_secs(6));
    assert_eq!(fetches(&listed), Vec::<&Fetch>::new());
    let shown = edited(&listed);
    assert!(
        shown.contains("⚫ **Steve** · seen <t:1690000000:R> · 12,345 guild experience in 7 days"),
        "{shown}"
    );
}

#[test]
fn after_an_hour_only_an_opening_reads_the_guild_again() {
    let (mut core, later) = opened_with_key();
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later);
    let ticks: Vec<Action> = (1..=120)
        .flat_map(|minute| core.handle(Event::Tick, later + Duration::from_secs(minute * 60)))
        .collect();
    assert_eq!(fetches(&ticks), Vec::<&Fetch>::new());
    let opened = officer_opens(&mut core, later + Duration::from_secs(121 * 60));
    assert_eq!(fetches(&opened), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
}

#[test]
fn without_a_key_the_page_asks_no_api() {
    let (mut core, now) = ready_core_with(settings().with_lookups(false));
    let opened = officer_opens(&mut core, now);
    assert_eq!(fetches(&opened), Vec::<&Fetch>::new());
    sends_over_time(&mut core, opened, now);
    let listed = feed(&mut core, steve_offline(), now + Duration::from_secs(6));
    // Only Mojang hears of Steve, whose name the directory does not know.
    assert_eq!(fetches(&listed), [&Fetch::UuidOfName("steve".into())]);
    assert!(edited(&listed).ends_with("⚫ **Steve** · not seen yet"));
}

#[test]
fn a_failed_guild_answer_shows_the_game_data_with_a_note() {
    let (mut core, later) = opened_with_key();
    let answer = core.handle(
        fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None),
        later + Duration::from_secs(2),
    );
    assert_eq!(
        edited(&answer),
        "## Member list\n3 members · 1 online now\n\
         **Guild Master**\n\
         🟢 **KRISTIAAAAAAAAAN** · online now\n\
         **Member**\n\
         ⚫ **Bob** · not seen yet\n\
         ⚫ **Steve** · seen <t:1690000000:R>\n\
         -# The Hypixel API didn't answer, so the guild data is missing."
    );
}

#[test]
fn the_members_page_and_automatic_ranks_wait_for_the_guild_data_with_the_same_words() {
    let reading = "-# Still reading the guild data from the Hypixel API.";
    let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "Steve", 1_690_000_000)]));
    let opened = officer_opens(&mut core, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let listed = feed(
        &mut core,
        steve_and_bob_offline(),
        now + Duration::from_secs(6),
    );
    let shown = edited(&listed);
    assert!(shown.ends_with(reading), "{shown}");
    let rules = vec![
        super::auto_ranks::rule("Member", None, None, None),
        super::auto_ranks::rule("Elite", Some(50_000), None, None),
    ];
    let (mut core, now) = ready_core_with((settings(), super::auto_ranks::members(rules)));
    let opened = core.handle(
        input("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, super::auto_ranks::ranked_list(), later);
    let shown = super::auto_ranks::preview(&mut core, later);
    assert!(shown.contains(reading), "{shown}");
}

#[test]
fn a_member_with_an_inactivity_notice_shows_as_away_until_its_end() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(7, "Steve")],
        player_names: super::auto_links::directory_knows(&["Steve"]),
        inactivity_notices: vec![InactivityNotice {
            member: NonZeroU64::new(7).unwrap(),
            reason: "vacation".into(),
            until: std::time::UNIX_EPOCH + Duration::from_secs(1_701_209_600),
        }],
        ..Kept::default()
    });
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("KRISTIAAAAAAAAAN"), now);
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let shown = edited(&feed(
        &mut core,
        four_members(),
        now + Duration::from_secs(6),
    ));
    assert!(
        shown.contains("🟢 **Steve** · online now · <@7> · away until <t:1701209600:f>"),
        "{shown}"
    );
    assert!(shown.contains("⚫ **Alex** · not seen yet\n"), "{shown}");
}

#[test]
fn admins_change_the_longest_inactivity_notice_on_the_members_page() {
    let (mut core, now) = ready_core();
    let opened = officer_opens(&mut core, now);
    assert_eq!(labels(panel_of(&opened)), ["Back"]);
    let opened = core.handle(input("open:members", &[], &[ADMIN_ROLE], false, "t2"), now);
    assert_eq!(
        values(panel_of(&opened)),
        [("Longest inactivity notice", "30d")]
    );
    let form = core.handle(click("form:inactivity.max_duration", &[], "b1"), now);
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
    let refused = core.handle(click("text:inactivity.max_duration", &["long"], "b2"), now);
    assert_eq!(
        private_text(&refused),
        "Write the duration as numbers and units, for example 30m, 1h30m, 2 weeks, or 1 month."
    );
    let actions = core.handle(
        click("text:inactivity.max_duration", &[" 2 weeks "], "b3"),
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
