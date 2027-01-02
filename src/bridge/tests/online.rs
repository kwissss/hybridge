use super::*;

fn online_slash(rank: &str, count: &str) -> Event {
    let mut event = slash("online", 7, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![rank.into(), count.into()];
    }
    event
}

// The captured list, with a second rank and member added.
pub(super) fn feed(core: &mut Core, now: Instant) -> Vec<Action> {
    let mut lines: Vec<&str> = ONLINE_LIST[..5].to_vec();
    lines.extend([
        "",
        "                             -- Officer --",
        "[MVP] Steve ●  ",
    ]);
    lines.extend([
        "",
        "Total Members: 2",
        "Online Members: 2",
        "Offline Members: 0",
        "-----------------------------------------------------",
    ]);
    lines
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect()
}

const SMALL: &str = "-# Quiet Harbor Lanterns · 2 members";
const BOTH_RANKS: &str = "**Guild Master** · 1\n`TIDEWATERRRRRRRR`\n\n**Officer** · 1\n`Steve`";
const OFFICERS: &str = "**Officer** · 1\n`Steve`";

fn edited(sections: &[&str]) -> Action {
    Action::EditResponse {
        interaction: interaction("t1"),
        card: sectioned(sections, GREEN),
    }
}

#[test]
fn online_filters_by_rank_and_counts() {
    let cases: [(&str, &str, &[&str]); 6] = [
        ("", "", &["🟢**2 members online**", BOTH_RANKS, SMALL]),
        (
            "officer",
            "",
            &[
                "🟢**1 member online with the rank Officer**",
                OFFICERS,
                SMALL,
            ],
        ),
        (
            "Member",
            "",
            &["🟢**0 members online with the rank Member**", SMALL],
        ),
        ("", "true", &["🟢**2 members online**", SMALL]),
        (
            "Officer",
            "true",
            &["🟢**1 member online with the rank Officer**", SMALL],
        ),
        (
            "Member",
            "true",
            &["🟢**0 members online with the rank Member**", SMALL],
        ),
    ];
    for (rank, count, sections) in cases {
        let (mut core, now) = settled_core();
        core.handle(online_slash(rank, count), now);
        let actions = feed(&mut core, now + Duration::from_secs(1));
        assert_eq!(
            actions
                .into_iter()
                .filter(|action| matches!(action, Action::EditResponse { .. }))
                .collect::<Vec<_>>(),
            [edited(sections)],
            "{rank} {count}"
        );
    }
}

#[test]
fn a_private_message_with_dots_adds_nobody_to_the_online_answer() {
    let (mut core, now) = settled_core();
    core.handle(online_slash("", ""), now);
    let mut lines: Vec<&str> = ONLINE_LIST[..5].to_vec();
    lines.push("From [VIP] Mallory: [MVP] Mallory ●  ");
    lines.extend(&ONLINE_LIST[5..]);
    let actions: Vec<Action> = lines
        .iter()
        .flat_map(|text| core.handle(line(text), now + Duration::from_secs(1)))
        .filter(|action| matches!(action, Action::EditResponse { .. }))
        .collect();
    assert_eq!(
        actions,
        [Action::EditResponse {
            interaction: interaction("t1"),
            card: sectioned(
                &[
                    "🟢**1 member online**",
                    "**Guild Master** · 1\n`TIDEWATERRRRRRRR`",
                    "-# Quiet Harbor Lanterns · 1 member",
                ],
                GREEN
            ),
        }]
    );
}

#[test]
fn a_long_online_list_ends_with_the_number_left_out() {
    let (mut core, now) = settled_core();
    core.handle(online_slash("", ""), now);
    let names: Vec<String> = (0..125)
        .map(|n| format!("[MVP++] Player_{n:02}_with_a_very_long_name ●  "))
        .collect();
    let mut lines = vec![
        "-----------------------------------------------------".to_string(),
        "Guild Name: Big Guild".into(),
    ];
    for (rank, chunk) in names.chunks(25).enumerate() {
        lines.push(format!("                 -- Rank {rank} --"));
        lines.push(chunk.concat());
    }
    lines.extend([
        "Total Members: 125".into(),
        "Online Members: 125".into(),
        "Offline Members: 0".into(),
    ]);
    let mut actions = Vec::new();
    for text in &lines {
        actions.extend(core.handle(line(text), now + Duration::from_secs(1)));
    }
    assert_eq!(left_out(&actions, "_with_a_very_long_name"), 125);
}

#[test]
fn linked_members_show_only_their_name_in_the_game() {
    let (mut core, now) = settled_core_with(Kept {
        links: vec![super::player_links::link(77, "steve")],
        player_names: super::player_links::directory_knows(&["steve"]),
        ..Kept::default()
    });
    core.handle(online_slash("officer", ""), now);
    let actions = feed(&mut core, now + Duration::from_secs(1));
    assert!(
        actions.contains(&edited(&[
            "🟢**1 member online with the rank Officer**",
            OFFICERS,
            SMALL
        ])),
        "{actions:?}"
    );
}

// The one card of the answer stays within Discord's 4000 characters of text, and the shown
// names and the number that it leaves out add up to every member.
fn left_out(actions: &[Action], marker: &str) -> usize {
    let cards: Vec<&Card> = actions
        .iter()
        .filter_map(|action| match action {
            Action::EditResponse { card, .. } => Some(card),
            _ => None,
        })
        .collect();
    let [card] = cards.as_slice() else {
        panic!("not one card: {actions:?}");
    };
    let text = card.sections.join("\n");
    assert!(text.chars().count() <= 4000, "{}", text.chars().count());
    let more: usize = text
        .rsplit_once("\nand ")
        .and_then(|(_, rest)| rest.lines().next()?.strip_suffix(" more.")?.parse().ok())
        .expect("a line about the rest");
    assert!(more > 0);
    text.matches(marker).count() + more
}

fn feed_lines(core: &mut Core, lines: &[String], now: Instant) -> Vec<Action> {
    lines
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect()
}

fn big_list(names: &[String], rank: &str) -> Vec<String> {
    let mut lines = vec![
        "-----------------------------------------------------".to_string(),
        "Guild Name: Big Guild".into(),
        format!("                 -- {rank} --"),
        names
            .iter()
            .map(|name| format!("[MVP++] {name} ●  "))
            .collect::<String>(),
    ];
    lines.extend([
        format!("Total Members: {}", names.len()),
        format!("Online Members: {}", names.len()),
        "Offline Members: 0".into(),
    ]);
    lines
}

#[test]
fn one_rank_too_long_for_a_card_ends_with_the_number_left_out() {
    let names: Vec<String> = (0..125)
        .map(|n| format!("Player_{n:02}_with_a_very_long_name"))
        .collect();
    let (mut core, now) = settled_core();
    core.handle(online_slash("", ""), now);
    let actions = feed_lines(
        &mut core,
        &big_list(&names, "Member"),
        now + Duration::from_secs(1),
    );
    assert_eq!(left_out(&actions, "_with_a_very_long_name"), 125);
}

// Members in the game can run /g online themselves, so the game never gets the names.
#[test]
fn the_game_gets_the_online_count_and_where_the_list_went() {
    let cases = [
        (
            "Officer",
            "",
            "1 with the rank Officer online. List sent to Discord.",
        ),
        ("", "", "2 of 2 online. List sent to Discord."),
        ("Officer", "true", "1 with the rank Officer online."),
        ("", "true", "2 of 2 online."),
        ("Member", "", "Nobody with the rank Member is online."),
    ];
    for (rank, count, expected) in cases {
        let (mut core, now) = settled_core();
        let mut event = online_slash(rank, count);
        if let Event::SlashCommand(slash) = &mut event {
            slash.channel = GUILD_CHANNEL;
        }
        let actions = core.handle(event, now);
        let mut actions = echoed(&mut core, actions, now);
        actions.extend(feed(&mut core, now + Duration::from_secs(1)));
        let sent = sends_over_time(&mut core, actions, now + Duration::from_secs(1));
        assert!(sent.contains(&gc(expected)), "{rank} {count}: {sent:?}");
        assert!(
            !sent
                .iter()
                .any(|action| matches!(action, Action::SendInGame(text) if text.contains("Steve"))),
            "{rank} {count}: {sent:?}"
        );
    }
}

// A prefix command from a bridge channel gets the card that the slash command gets, as a reply.
#[test]
fn the_prefix_from_a_bridge_channel_gets_the_list_card_as_a_reply() {
    let cases = [
        (
            "!online",
            "2 of 2 online. List sent to Discord.",
            Some(["🟢**2 members online**", BOTH_RANKS, SMALL]),
        ),
        (
            "!online Officer",
            "1 with the rank Officer online. List sent to Discord.",
            Some([
                "🟢**1 member online with the rank Officer**",
                OFFICERS,
                SMALL,
            ]),
        ),
        (
            "!online Member",
            "Nobody with the rank Member is online.",
            None,
        ),
    ];
    for (content, expected, card) in cases {
        let (mut core, now) = settled_core();
        let actions = core.handle(discord("Alice", content), now);
        let mut actions = echoed(&mut core, actions, now);
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
        actions.extend(feed(&mut core, now + Duration::from_secs(1)));
        let count = core.handle(Event::Tick, now + Duration::from_secs(2));
        actions.extend(shown_back(&mut core, count, now + Duration::from_secs(2)));
        let replies: Vec<&Action> = actions
            .iter()
            .filter(|action| matches!(action, Action::Reply { .. }))
            .collect();
        let expected_replies: Vec<Action> = card
            .map(|sections| super::invites::in_channel(sectioned(&sections, GREEN)))
            .into_iter()
            .collect();
        assert_eq!(
            replies,
            expected_replies.iter().collect::<Vec<_>>(),
            "{content}"
        );
        assert_eq!(
            sends_over_time(&mut core, actions, now + Duration::from_secs(1)),
            [
                gc(&format!("Alice: {content}")),
                Action::SendInGame(ONLINE_QUERY.into()),
                gc(expected),
            ],
            "{content}"
        );
    }
}

// The game never gets the names, so a player in the game gets the count, and the guild channel
// gets the list.
#[test]
fn online_in_the_game_posts_the_list_to_the_guild_channel() {
    let (mut core, now) = settled_core_with(knows_steve());
    let later = now + Duration::from_secs(1);
    let mut actions = core.handle(line("Guild > [VIP] Steve [Member]: !online"), now);
    actions.extend(feed(&mut core, later));
    let actions = shown_back(&mut core, actions, later);
    let card = sectioned(&["🟢**2 members online**", BOTH_RANKS, SMALL], GREEN);
    assert!(
        actions.contains(&Action::PostCard {
            channel: GUILD_CHANNEL,
            card
        }),
        "{actions:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [
            Action::SendInGame(ONLINE_QUERY.into()),
            gc("2 of 2 online. List sent to Discord.")
        ]
    );
}

#[test]
fn online_in_the_game_says_only_the_count_while_the_guild_channel_is_closed() {
    let (mut core, now) = settled_core_with(knows_steve());
    let later = now + Duration::from_secs(1);
    core.handle(
        access_on(
            SERVER,
            BotAccess {
                channels: HashMap::from([(GUILD_CHANNEL, false)]),
                ..BotAccess::default()
            },
        ),
        now,
    );
    let mut actions = core.handle(line("Guild > [VIP] Steve [Member]: !online"), now);
    actions.extend(feed(&mut core, later));
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::PostCard { .. })),
        "{actions:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [
            Action::SendInGame(ONLINE_QUERY.into()),
            gc("2 of 2 online.")
        ]
    );
}

// The answer to /online in a core that has read no list before, with this line in place of the
// guild's name. The login's read of the member list goes first.
fn first_online_card(name: &str) -> Vec<Action> {
    let (mut core, now) = ready_core();
    let list = ONLINE_LIST.map(|text| match text {
        "Guild Name: Quiet Harbor Lanterns" => name.to_string(),
        text => text.to_string(),
    });
    let mut actions = core.handle(online_slash("", ""), now);
    actions.extend(feed_lines(&mut core, &list, now));
    let sent = sends_over_time(&mut core, actions, now);
    assert!(
        sent.contains(&Action::SendInGame(ONLINE_QUERY.into())),
        "{sent:?}"
    );
    feed_lines(&mut core, &list, now + Duration::from_secs(6))
        .into_iter()
        .filter(|action| matches!(action, Action::EditResponse { .. }))
        .collect()
}

#[test]
fn online_shows_the_guild_name_escaped_or_the_number_alone_before_it_is_known() {
    for (name, small) in [
        ("", "-# 1 member"),
        (
            "Guild Name: _Ember_Fall_",
            "-# \\_Ember\\_Fall\\_ · 1 member",
        ),
    ] {
        assert_eq!(
            first_online_card(name),
            [edited(&[
                "🟢**1 member online**",
                "**Guild Master** · 1\n`TIDEWATERRRRRRRR`",
                small
            ])],
            "{name}"
        );
    }
}

// Hypixel can head the list with a rank that nobody online has.
#[test]
fn online_leaves_out_a_rank_without_an_online_member() {
    let (mut core, now) = settled_core();
    core.handle(online_slash("", ""), now);
    let mut lines: Vec<&str> = ONLINE_LIST[..6].to_vec();
    lines.extend(["                             -- Officer --", ""]);
    lines.extend(&ONLINE_LIST[6..]);
    let actions: Vec<Action> = (lines.iter())
        .flat_map(|text| core.handle(line(text), now + Duration::from_secs(1)))
        .filter(|action| matches!(action, Action::EditResponse { .. }))
        .collect();
    assert_eq!(
        actions,
        [edited(&[
            "🟢**1 member online**",
            "**Guild Master** · 1\n`TIDEWATERRRRRRRR`",
            "-# Quiet Harbor Lanterns · 1 member"
        ])]
    );
}
