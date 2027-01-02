use super::guild_notifications::{LEVEL_UP, notification_text};
use super::marks::list_long_marks;
use super::members_page::{feed, four_members, list_of, listed};
use super::own_permissions::read_sent;
use super::player_links::directory_knows;
use super::*;

fn steve_known() -> (Core, Instant) {
    ready_core_with((
        settings().with_lookups(false),
        Kept {
            player_names: directory_knows(&["Steve"]),
            ..Kept::default()
        },
    ))
}

// The first /list asks the game for the member list, which comes on the next tick, and the
// guild info goes out after it. The time returned is after the cooldown.
pub(super) fn read_list(core: &mut Core, list: Vec<Event>, now: Instant) -> Instant {
    core.handle(slash("list", 9, "t0"), now);
    sends_over_time(core, Vec::new(), now);
    let listed = now + Duration::from_secs(6);
    feed(core, list, listed);
    guild_info_sent(core, listed);
    now + Duration::from_secs(11)
}

fn card_of(actions: &[Action]) -> &Card {
    match actions {
        [
            Action::Respond {
                response: Response::Card(card),
                ..
            },
        ] => card,
        _ => panic!("{actions:?}"),
    }
}

#[test]
fn list_shows_every_member_by_rank_with_a_dot_on_the_online_members() {
    let (mut core, now) = steve_known();
    let later = read_list(&mut core, four_members(), now);
    let actions = core.handle(slash("list", 9, "t1"), later);
    assert_eq!(
        card_of(&actions).sections,
        [
            "**4 members**".to_string(),
            "**Guild Master** · 1\n🟢**TIDEWATERRRRRRRR**\n\n\
             **Officer** · 1\n🟢**Steve**\n\n\
             **Member** · 2\nAlex · Bob"
                .to_string(),
            "-# Quiet Harbor Lanterns · 2 online".to_string(),
        ]
    );
}

#[test]
fn list_counts_a_guild_of_one_member_in_the_singular() {
    let (mut core, now) = steve_known();
    let alone = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
    ]);
    let later = read_list(&mut core, alone, now);
    let actions = core.handle(slash("list", 9, "t1"), later);
    assert_eq!(card_of(&actions).sections[0], "**1 member**");
}

#[test]
fn a_private_message_with_dots_adds_nobody_to_the_member_list() {
    let (mut core, now) = steve_known();
    let mut list = four_members();
    list.insert(5, listed("From [VIP] Mallory: [MVP] Mallory ●  ", &[true]));
    let later = read_list(&mut core, list, now);
    let actions = core.handle(slash("list", 9, "t1"), later);
    assert_eq!(card_of(&actions).sections[0], "**4 members**");
}

// A dot that lost its color shows fewer online names than the online count, so the old list
// with its online names stays.
#[test]
fn a_member_list_whose_online_dots_do_not_add_up_keeps_the_old_one() {
    let (mut core, now) = steve_known();
    let later = read_list(&mut core, four_members(), now) + Duration::from_secs(60);
    let opened = super::members_page::officer_opens(&mut core, later);
    assert_eq!(
        sends_over_time(&mut core, opened, later),
        [Action::SendInGame("g members".into())]
    );
    let mut list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Officer --"),
        line("[VIP] Steve ●  "),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  ", &[false, false]),
    ]);
    let count = list.len() - 2;
    list[count] = line("Online Members: 2");
    feed(&mut core, list, later + Duration::from_secs(6));
    let actions = core.handle(slash("list", 9, "t1"), later + Duration::from_secs(6));
    assert_eq!(card_of(&actions).sections[0], "**4 members**");
}

// The login's read of the member list is on its way.
#[test]
fn list_before_the_first_member_list_waits_for_it() {
    let (mut core, now) = steve_known();
    let actions = core.handle(slash("list", 9, "t0"), now);
    assert_eq!(
        actions,
        [reply(
            "t0",
            answer(
                "Guild Members",
                "The bridge has not read the member list yet. Try again in a minute.",
                RED
            ),
            true
        ),]
    );
    assert_eq!(sends_over_time(&mut core, actions, now), []);
}

// 125 members, Hypixel's largest guild, in rows of 5 as the member list writes them, all online.
pub(super) fn full_guild(name: impl Fn(usize) -> String) -> (Vec<String>, Vec<Event>) {
    let names: Vec<String> = (0..125).map(name).collect();
    let mut rows = vec![line("                             -- Guild Master --")];
    rows.extend(names.chunks(5).map(|row| {
        let text: String = row.iter().map(|name| format!("{name} ●  ")).collect();
        listed(&text, &[true; 5])
    }));
    (names, list_of(rows))
}

pub(super) fn full_guild_core(names: &[String], list: Vec<Event>) -> (Core, Instant) {
    let known: Vec<&str> = names.iter().map(String::as_str).collect();
    let (mut core, now) = ready_core_with((
        settings().with_lookups(false),
        Kept {
            player_names: directory_knows(&known),
            ..Kept::default()
        },
    ));
    let later = read_list(&mut core, list, now);
    (core, later)
}

fn text_length(card: &Card) -> usize {
    card.sections
        .iter()
        .map(|section| section.chars().count())
        .sum()
}

#[test]
fn a_guild_of_125_members_with_the_longest_names_fits_in_one_message() {
    let (names, list) = full_guild(|index| format!("LongestNameN{index:04}"));
    let (mut core, later) = full_guild_core(&names, list);
    let actions = core.handle(slash("list", 9, "t1"), later);
    let card = card_of(&actions);
    assert_eq!(card.sections[0], "**125 members**");
    for name in &names {
        assert!(
            card.sections[1].contains(&format!("🟢**{name}**")),
            "{name}"
        );
    }
    // Discord allows 4000 characters of text in a message with layout components.
    assert!(text_length(card) <= 4000, "{}", text_length(card));
}

// The longest names that differ: 12 underscores, each with its escape, and a number.
fn underscored(index: usize) -> String {
    format!("{}{index:04}", "_".repeat(12))
}

#[test]
fn a_full_guild_past_the_text_limit_shows_every_name_without_the_dots_and_the_bold() {
    for (names, long_marks) in [
        (full_guild(|index| format!("LongestNameN{index:04}")), true),
        (full_guild(underscored), false),
    ] {
        let (names, list) = names;
        let (mut core, later) = full_guild_core(&names, list);
        if long_marks {
            list_long_marks(&mut core, later);
        }
        let actions = core.handle(slash("list", 9, "t1"), later);
        let card = card_of(&actions);
        let shown = names.join(" · ").replace('_', "\\_");
        assert_eq!(
            card.sections,
            [
                "**125 members**".to_string(),
                format!("**Guild Master** · 125\n{shown}"),
                "-# Quiet Harbor Lanterns · 125 online".to_string(),
            ]
        );
        assert!(text_length(card) <= 4000, "{}", text_length(card));
    }
}

#[test]
fn names_past_the_text_limit_end_in_a_count_of_the_rest() {
    let (names, list) = full_guild(|index| format!("{}{index:02x}", "_".repeat(14)));
    let (mut core, later) = full_guild_core(&names, list);
    let actions = core.handle(slash("list", 9, "t1"), later);
    let card = card_of(&actions);
    // Each name takes 30 characters with its escapes, and 3 for the dot between two names. After
    // the 15 and 37 of the first and the small line, the 23 of the heading, and the 12 of the last
    // line, 118 names fit in 4000.
    let last = format!(" · {}75\nand 7 more.", "\\_".repeat(14));
    assert!(card.sections[1].ends_with(&last), "{}", card.sections[1]);
    assert!(text_length(card) <= 4000, "{}", text_length(card));
}

// Hypixel names the guild at the top of each list, so only a list without that line shows it.
#[test]
fn list_without_a_known_guild_name_ends_with_the_number_alone() {
    let (mut core, now) = steve_known();
    let mut list = four_members();
    list.remove(1);
    let later = read_list(&mut core, list, now);
    let actions = core.handle(slash("list", 9, "t1"), later);
    assert_eq!(card_of(&actions).sections[2], "-# 2 online");
}

#[test]
fn list_escapes_the_guilds_name() {
    let (mut core, now) = steve_known();
    let mut list = four_members();
    list[1] = line("Guild Name: _Ember_Fall_");
    let later = read_list(&mut core, list, now);
    let actions = core.handle(slash("list", 9, "t1"), later);
    assert_eq!(
        card_of(&actions).sections[2],
        "-# \\_Ember\\_Fall\\_ · 2 online"
    );
}

#[test]
fn list_from_a_bridge_channel_stays_out_of_the_game() {
    let (mut core, now) = steve_known();
    let later = read_list(&mut core, four_members(), now);
    let actions = core.handle(slash_in(GUILD_CHANNEL, "list", None), later);
    assert!(matches!(card_of(&actions).sections[..], [_, _, _]));
    assert_eq!(sends_over_time(&mut core, actions, later), []);
}

// The directory knows Steve, and the bridge account from its login, so only Alex and Bob wait.
#[test]
fn each_listed_name_that_the_directory_does_not_know_is_looked_up_at_arrival() {
    let (mut core, now) = steve_known();
    core.handle(slash("list", 9, "t0"), now);
    sends_over_time(&mut core, Vec::new(), now);
    let actions = feed(&mut core, four_members(), now + Duration::from_secs(6));
    assert_eq!(
        super::members_page::fetches(&actions),
        [&Fetch::UuidsOfNames(vec!["alex".into(), "bob".into()])]
    );
}

// The member list holds Alex as pending until Mojang names him, and then his link gets the
// roles of his rank.
#[test]
fn a_linked_member_whom_the_directory_did_not_know_gets_the_roles_once_mojang_names_them() {
    let member = NonZeroU64::new(32).unwrap();
    let officer = NonZeroU64::new(33).unwrap();
    let (mut core, now) = connected_core_with((
        settings()
            .with_guild_member_roles(vec![member])
            .with_rank_roles(vec![("Officer".into(), officer)]),
        Kept {
            links: vec![super::player_links::link(8, "Alex")],
            ..Kept::default()
        },
    ));
    core.handle(Event::Tick, now);
    let listed = feed(
        &mut core,
        list_of(vec![
            line("                             -- Officer --"),
            listed("[VIP] Alex ●  ", &[true]),
        ]),
        now,
    );
    assert!(
        listed.contains(&Action::Fetch(Fetch::UuidOfName("alex".into()))),
        "{listed:?}"
    );
    let actions = core.handle(super::player_links::mojang("Alex"), now);
    assert!(
        actions.contains(&Action::SyncRoles(MemberSync {
            server: None,
            member: super::player_links::id(8),
            add: vec![member, officer],
            remove: vec![],
            nickname: None,
            roles_keeping_name: Vec::new(),
            in_run: false,
            reason: "Alex is Officer in the guild".into(),
        })),
        "{actions:?}"
    );
}

#[test]
fn a_player_whom_mojang_cannot_name_shows_by_the_name_of_the_join() {
    let (mut core, now) = steve_known();
    let later = read_list(&mut core, four_members(), now);
    core.handle(line("[VIP] Stevie joined the guild!"), later);
    core.handle(no_player("stevie"), later);
    let actions = core.handle(slash("list", 9, "t1"), later);
    assert_eq!(
        card_of(&actions).sections,
        [
            "**5 members**".to_string(),
            "**Guild Master** · 1\n🟢**TIDEWATERRRRRRRR**\n\n\
             **Officer** · 1\n🟢**Steve**\n\n\
             **Member** · 2\nAlex · Bob\n\n\
             **Rank not known yet** · 1\nStevie"
                .to_string(),
            "-# Quiet Harbor Lanterns · 2 online".to_string(),
        ]
    );
}

// The page asks for a fresh list and /list for any list while the login's read is on its way,
// and its answer serves both.
#[test]
fn requests_while_a_read_is_on_its_way_join_it() {
    let (mut core, now) = steve_known();
    let mut actions = super::members_page::officer_opens(&mut core, now);
    actions.extend(core.handle(slash("list", 9, "t0"), now));
    assert_eq!(sends_over_time(&mut core, actions, now), []);
    feed(&mut core, four_members(), now + Duration::from_secs(6));
    guild_info_sent(&mut core, now + Duration::from_secs(6));
    let answered = core.handle(slash("list", 9, "t1"), now + Duration::from_secs(11));
    assert_eq!(card_of(&answered).sections[0], "**4 members**");
}

const OUTSIDE_GUILD: &str = "You must be in a guild to use this command!";

// Hypixel refuses the member list while the account is in no guild, so the bridge asks only
// every five minutes, to see whether the account joined one.
#[test]
fn the_member_list_waits_while_the_account_is_outside_a_guild() {
    let (mut core, now) = steve_known();
    core.handle(line(OUTSIDE_GUILD), now);
    let asked = core.handle(slash("list", 9, "t0"), now);
    let mut sent = sends_over_time(&mut core, asked, now);
    for minute in 1..=4 {
        let later = now + Duration::from_secs(60 * minute);
        sent.extend(sends_over_time(&mut core, Vec::new(), later));
    }
    assert_eq!(sent, []);
    let later = now + Duration::from_secs(300);
    let checked = core.handle(Event::Tick, later);
    assert_eq!(
        sends_over_time(&mut core, checked, later),
        [Action::SendInGame("g members".into())]
    );
    let listed = feed(&mut core, four_members(), later);
    assert_eq!(
        sends_over_time(&mut core, listed, later),
        [
            read_sent(),
            Action::SendInGame("g info".into()),
            // The first read of the 6 hours, which waited for a guild.
            Action::SendInGame("g members".into())
        ]
    );
}

// Hypixel frames a guild level-up with dashed lines, as it frames the member list.
#[test]
fn a_guild_level_up_while_the_member_list_is_read_is_posted_and_the_list_still_reads() {
    let (mut core, now) = steve_known();
    core.handle(slash("list", 9, "t0"), now);
    sends_over_time(&mut core, Vec::new(), now);
    let level_up = after_the_wait(&mut core, line(LEVEL_UP), now + Duration::from_secs(1));
    assert_eq!(
        without_saves(level_up),
        [card_to(
            GUILD_CHANNEL,
            notification_text("The guild has reached level **12**!", GREEN)
        )]
    );
    feed(&mut core, four_members(), now + Duration::from_secs(6));
    guild_info_sent(&mut core, now + Duration::from_secs(6));
    let actions = core.handle(slash("list", 9, "t1"), now + Duration::from_secs(11));
    assert_eq!(card_of(&actions).sections[0], "**4 members**");
}

// Nobody asks for a player here, so a read of a profile would be a lookup on a schedule.
#[test]
fn two_days_read_the_member_list_every_six_hours_and_no_profile_of_an_unlinked_member() {
    let known = Kept {
        player_names: directory_knows(&["TIDEWATERRRRRRRR", "Steve", "Alex", "Bob"]),
        ..Kept::default()
    };
    let settings = Settings::default()
        .with_guild_channel(Some(GUILD_CHANNEL))
        .with_lookups(true);
    let (mut core, now) = ready_core_with((settings, known));
    let mut actions = feed(&mut core, four_members(), now);
    let mut hours = Vec::new();
    for seconds in (0..=48 * 3600).step_by(10) {
        let at = now + Duration::from_secs(seconds);
        let ticked = core.handle(Event::Tick, at);
        if ticked.contains(&Action::SendInGame("g members".into())) {
            hours.push(seconds / 3600);
            actions.extend(feed(&mut core, four_members(), at));
        }
        actions.extend(ticked);
    }
    let profiles: Vec<&Action> = (actions.iter())
        .filter(|action| matches!(action, Action::Fetch(Fetch::Player(_))))
        .collect();
    assert_eq!(profiles, Vec::<&Action>::new());
    assert_eq!(hours, [6, 12, 18, 24, 30, 36, 42, 48]);
}

// The refresh catches changes that guild notifications missed, whatever the settings are.
#[test]
fn the_member_list_is_read_every_six_hours_without_any_feature_that_needs_it() {
    let (mut core, now) = steve_known();
    let later = read_list(&mut core, four_members(), now);
    core.handle(Event::Tick, later);
    let before = now + Duration::from_secs(6 * 3600 - 60);
    assert_eq!(sends(core.handle(Event::Tick, before)), []);
    let due = now + Duration::from_secs(6 * 3600 + 60);
    assert_eq!(
        sends(core.handle(Event::Tick, due)),
        [Action::SendInGame("g members".into())]
    );
}

// The line does not say which rank the old Guild Master has now, so a new list gives both ranks.
#[test]
fn a_transfer_of_the_guild_master_rank_reads_the_list_with_the_new_ranks() {
    let (mut core, now) = ready_core_with((
        settings().with_lookups(false),
        Kept {
            player_names: directory_knows(&["Steve", "Alex"]),
            ..Kept::default()
        },
    ));
    let list = |master: &str, officer: &str| {
        list_of(vec![
            line("                             -- Guild Master --"),
            listed(&format!("[MVP+] {master} ●  "), &[true]),
            line("                             -- Officer --"),
            listed(&format!("[MVP+] {officer} ●  "), &[true]),
        ])
    };
    feed(&mut core, list("Alex", "Steve"), now);
    all_permissions(&mut core, now);
    let later = guild_info_answered(&mut core, now);
    let before = core.handle(slash("list", 9, "t1"), later);
    assert_eq!(
        card_of(&before).sections[1],
        "**Guild Master** · 1\n🟢**Alex**\n\n**Officer** · 1\n🟢**Steve**"
    );
    let transfer = line("[MVP+] Alex transferred Guild Master rank to [MVP+] Steve");
    let transferred = core.handle(transfer, later);
    assert_eq!(sends(transferred), [Action::SendInGame("g members".into())]);
    let later = later + Duration::from_secs(1);
    feed(&mut core, list("Steve", "Alex"), later);
    let after = core.handle(slash("list", 9, "t2"), later + Duration::from_secs(10));
    assert_eq!(
        card_of(&after).sections[1],
        "**Guild Master** · 1\n🟢**Steve**\n\n**Officer** · 1\n🟢**Alex**"
    );
}
