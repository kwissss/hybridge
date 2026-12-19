use super::*;

fn online_slash(rank: &str, count: &str) -> Event {
    let mut event = slash("online", 7, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![rank.into(), count.into()];
    }
    event
}

// The captured list, with a second rank and member added.
fn feed(core: &mut Core, now: Instant) -> Vec<Action> {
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

fn edited(description: &str) -> Action {
    Action::EditResponse {
        token: "t1".into(),
        card: answer("Online Members: 2 of 2", description, GREEN),
    }
}

#[test]
fn online_filters_by_rank_and_counts() {
    let cases = [
        (
            "",
            "",
            "**Guild Master**\n`[VIP+] KRISTIAAAAAAAAAN`\n**Officer**\n`[MVP] Steve`",
        ),
        ("officer", "", "**Officer**\n`[MVP] Steve`"),
        ("Member", "", "Nobody with the rank Member is online."),
        ("", "true", "2 of 2 online."),
        ("Officer", "true", "1 with the rank Officer online."),
    ];
    for (rank, count, description) in cases {
        let (mut core, now) = ready_core();
        core.handle(online_slash(rank, count), now);
        let actions = feed(&mut core, now + Duration::from_secs(1));
        assert_eq!(
            actions
                .into_iter()
                .filter(|action| matches!(action, Action::EditResponse { .. }))
                .collect::<Vec<_>>(),
            [edited(description)],
            "{rank} {count}"
        );
    }
}

#[test]
fn a_private_message_with_dots_adds_nobody_to_the_online_answer() {
    let (mut core, now) = ready_core();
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
            token: "t1".into(),
            card: answer(
                "Online Members: 1 of 1",
                "**Guild Master**\n`[VIP+] KRISTIAAAAAAAAAN`",
                GREEN
            ),
        }]
    );
}

#[test]
fn a_long_online_list_ends_with_the_number_left_out() {
    let (mut core, now) = ready_core();
    core.handle(online_slash("", ""), now);
    let names: Vec<String> = (0..125)
        .map(|n| format!("[MVP++] Player_{n:02}_with_a_long_name ●  "))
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
    assert_eq!(left_out(&actions, "_with_a_long_name"), 125);
}

#[test]
fn linked_members_show_their_discord_name() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![super::auto_links::link(77, "steve")],
        player_names: super::auto_links::directory_knows(&["steve"]),
        ..Kept::default()
    });
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(online_slash("officer", ""), now);
    let actions = feed(&mut core, now + Duration::from_secs(1));
    assert!(
        actions.contains(&edited("**Officer**\n`[MVP] Steve` <@77>")),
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
        .and_then(|(_, rest)| rest.strip_suffix(" more.")?.parse().ok())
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
    let names: Vec<String> = (0..125).map(|n| format!("Linked_Player_{n:02}")).collect();
    let links = names
        .iter()
        .enumerate()
        .map(|(n, name)| Link {
            discord: NonZeroU64::new(100_000_000_000_000_000 + n as u64).unwrap(),
            uuid: super::auto_links::uuid_for(name),
        })
        .collect();
    let known: Vec<&str> = names.iter().map(String::as_str).collect();
    let (mut core, now) = connected_core_with(Kept {
        links,
        player_names: super::auto_links::directory_knows(&known),
        ..Kept::default()
    });
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(online_slash("", ""), now);
    let actions = feed_lines(
        &mut core,
        &big_list(&names, "Member"),
        now + Duration::from_secs(1),
    );
    assert_eq!(left_out(&actions, "Linked_Player_"), 125);
}

#[test]
fn the_game_gets_the_same_online_facts_as_discord() {
    let cases = [
        ("Officer", "", "1 with the rank Officer online, Steve."),
        ("", "", "2 of 2 online, KRISTIAAAAAAAAAN, Steve."),
        ("Officer", "true", "1 with the rank Officer online."),
        ("", "true", "2 of 2 online."),
        ("Member", "", "Nobody with the rank Member is online."),
    ];
    for (rank, count, expected) in cases {
        let (mut core, now) = ready_core();
        let mut event = online_slash(rank, count);
        if let Event::SlashCommand(slash) = &mut event {
            slash.channel = GUILD_CHANNEL;
        }
        let mut actions = core.handle(event, now);
        actions.extend(feed(&mut core, now + Duration::from_secs(1)));
        let sent = sends_over_time(&mut core, actions, now + Duration::from_secs(1));
        assert!(sent.contains(&gc(expected)), "{rank} {count}: {sent:?}");
    }
}

#[test]
fn names_that_do_not_fit_the_game_line_become_a_count() {
    let names: Vec<String> = (0..40).map(|n| format!("Player_{n:02}")).collect();
    let (mut core, now) = ready_core_with(knows_steve());
    let mut actions = core.handle(line("Guild > [VIP] Steve [Member]: !online"), now);
    actions.extend(feed_lines(
        &mut core,
        &big_list(&names, "Member"),
        now + Duration::from_secs(1),
    ));
    let sent = sends_over_time(&mut core, actions, now + Duration::from_secs(1));
    // 252 bytes of room after "gc ": 15 for the count, 11 for each name with its comma,
    // and 13 for " and 20 more.".
    let shown = names[..20].join(", ");
    assert!(
        sent.contains(&gc(&format!("40 of 40 online, {shown} and 20 more."))),
        "{sent:?}"
    );
}

#[test]
fn a_line_that_the_filter_guard_lengthens_still_fits() {
    // Twelve digits are a valid name, and the guard writes them with commas.
    let names: Vec<String> = (0..60).map(|n| format!("1234567890{n:02}")).collect();
    let (mut core, now) = ready_core_with(knows_steve());
    let mut actions = core.handle(line("Guild > [VIP] Steve [Member]: !online"), now);
    actions.extend(feed_lines(
        &mut core,
        &big_list(&names, "Member"),
        now + Duration::from_secs(1),
    ));
    for second in 1..=5 {
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
    }
    let online = actions
        .iter()
        .find_map(|action| match action {
            Action::SendInGame(text) if text.starts_with("gc 60 of 60 online, ") => {
                Some(text.clone())
            }
            _ => None,
        })
        .expect("the answer goes to the game");
    assert!(online.contains("123,456,789,0"), "{online}");
    assert!(online.len() <= 255, "{} bytes: {online}", online.len());
    // The bridge channel shows the answer as the game got it.
    let shown = actions
        .iter()
        .find_map(|action| match action {
            Action::PostChat(ChatPost {
                lines: RelayedLines::Embeds(embeds),
                ..
            }) => embeds
                .iter()
                .find(|embed| embed.text.starts_with("60 of 60 online, "))
                .map(|embed| embed.text.clone()),
            _ => None,
        })
        .expect("the answer reaches the bridge channel");
    assert_eq!(shown, online["gc ".len()..]);
}
