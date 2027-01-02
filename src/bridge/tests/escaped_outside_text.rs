// Text that the bridge did not write, such as a guild's name, a guild rank, a typed command, a
// typed reason, or a typed MOTD line, shows in Discord text with its Markdown escaped.
use super::moderation::officer_slash;
use super::motd::{after, answer_steps, feed, motd_list, page_text, submit};
use super::offers::{info, queued};
use super::*;

const GUILD: &str = "_Ember_Fall_";

// The captured online list, with a guild name and a second rank that Discord would format, and
// its counts with Steve.
fn online_list(guild: &str, rank: &str) -> Vec<String> {
    let mut lines: Vec<String> = ONLINE_LIST[..5]
        .iter()
        .map(|text| text.replace("Quiet Harbor Lanterns", guild))
        .collect();
    lines.extend([
        String::new(),
        format!("                             -- {rank} --"),
        "[MVP] Steve ●  ".into(),
    ]);
    lines.extend(ONLINE_LIST[5..].iter().map(|text| match *text {
        "Total Members: 1" => "Total Members: 2".into(),
        "Online Members: 1" => "Online Members: 2".into(),
        _ => text.to_string(),
    }));
    lines
}

fn feed_list(core: &mut Core, guild: &str, rank: &str, now: Instant) -> Vec<Action> {
    online_list(guild, rank)
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect()
}

fn texts(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Respond {
                response:
                    Response::PrivateCard(card) | Response::Card(card) | Response::UpdateCard(card),
                ..
            }
            | Action::EditResponse { card, .. }
            | Action::Audit { card, .. }
            | Action::Alert { card, .. } => Some(card.sections.join("\n")),
            Action::Post {
                post: Post::Dm { card, .. } | Post::Card { card, .. },
                ..
            } => Some(card.sections.join("\n")),
            _ => None,
        })
        .collect()
}

fn shows(actions: &[Action], text: &str) -> bool {
    texts(actions).iter().any(|shown| shown.contains(text))
}

#[test]
fn the_leave_question_escapes_the_guilds_name() {
    let (mut core, now) = ready_core();
    feed_list(&mut core, GUILD, "Officer", now);
    all_permissions(&mut core, now);
    let mut leave = officer_slash("leave", &[], "t1");
    if let Event::SlashCommand(slash) = &mut leave {
        slash.roles = vec![NonZeroU64::new(ADMIN_ROLE).unwrap()];
    }
    let asked = core.handle(leave, now);
    assert!(
        shows(&asked, "Leave **\\_Ember\\_Fall\\_**? Guild chat stops"),
        "{asked:?}"
    );
}

#[test]
fn a_waitlist_offer_escapes_the_guilds_name_but_not_in_its_command() {
    let (settings, kept) = queued(&[8, 9]);
    let (mut core, now) = connected_core_with((settings, kept));
    core.handle(Event::Connected(Side::Discord), now);
    feed_list(&mut core, GUILD, "Officer", now);
    let info = info("Members: 124/125")
        .into_iter()
        .map(|event| match event {
            Event::ChatLine(chat) => line(&chat.text.replace("Quiet Harbor Lanterns", GUILD)),
            event => event,
        });
    let dm = offers::feed(&mut core, info.collect(), now);
    assert!(
        shows(&dm, "### 🎟️ A slot in \\_Ember\\_Fall\\_ is yours\n"),
        "{dm:?}"
    );
    assert!(shows(&dm, "`/guild join _Ember_Fall_`"), "{dm:?}");
    let left = core.handle(super::player_links::press("offer:decline", 9), now);
    assert!(
        shows(&left, "You left the waitlist of \\_Ember\\_Fall\\_\n"),
        "{left:?}"
    );
}

#[test]
fn the_online_answer_escapes_the_rank_on_discord_only() {
    let (mut core, now) = settled_core();
    let mut online = slash("online", 7, "t1");
    if let Event::SlashCommand(slash) = &mut online {
        slash.arguments = vec!["Top_Dog".into(), String::new()];
    }
    core.handle(online, now);
    let actions = feed_list(&mut core, "Quiet Harbor Lanterns", "Top_Dog", after(now, 1));
    assert!(
        shows(
            &actions,
            "🟢**1 member online with the rank Top\\_Dog**\n**Top\\_Dog** · 1\n`Steve`"
        ),
        "{actions:?}"
    );
}

#[test]
fn the_alert_of_a_daily_limit_escapes_the_typed_command() {
    let (mut core, now) = ranked_core_with((settings().with_mute_limit(Some(0)), ranked_kept()));
    let actions = core.handle(officer_slash("mute", &["_Bob_", "1h"], "t1"), now);
    let command = "/mute \\_Bob\\_ 1h";
    assert!(
        actions.contains(&limit_alert(command, "0 mutes", None, 3)),
        "{actions:?}"
    );
}

#[test]
fn a_ban_escapes_its_typed_reason() {
    let (mut core, now) = connected_core();
    for text in ONLINE_LIST {
        core.handle(line(text), now);
    }
    core.handle(
        officer_slash("ban", &["Steve", "**spam** _here_"], "t1"),
        now,
    );
    let actions = core.handle(super::bans::steve(), now);
    let reason = "\\*\\*spam\\*\\* \\_here\\_";
    assert!(
        shows(&actions, &format!("**Reason** · {reason}")),
        "{actions:?}"
    );
    assert!(
        shows(&actions, &format!("**Reason** · {reason}")),
        "{actions:?}"
    );
}

#[test]
fn a_motd_line_that_did_not_save_shows_escaped() {
    let (mut core, now) = settled_core();
    submit(
        &mut core,
        &["Welcome!"],
        "Welcome!\nBe *nice*\nEvent_at_8",
        now,
    );
    feed(&mut core, &motd_list(&["Welcome!"]), after(now, 1));
    let refused = "The Guild MOTD can only be 9 lines!";
    let (_, actions) = answer_steps(
        &mut core,
        &["Set line #2 to 'Be *nice*'!", refused],
        after(now, 1),
    );
    let shown = page_text(super::motd::edited(&actions));
    assert!(shown.contains("- Line 3: Event\\_at\\_8"), "{shown}");
}

#[test]
fn a_one_line_query_answer_shows_escaped() {
    let (mut core, now) = settled_core();
    let mut member = slash_with_roles("member", 7, "t1", &[OFFICER_ROLE]);
    if let Event::SlashCommand(slash) = &mut member {
        slash.arguments = vec!["No_Such_One".into()];
    }
    core.handle(member, now);
    let actions = core.handle(
        line("Can't find a player by the name of 'No_Such_One'"),
        now,
    );
    assert!(
        shows(
            &actions,
            "Can't find a player by the name of 'No\\_Such\\_One'"
        ),
        "{actions:?}"
    );
}

#[test]
fn the_member_list_escapes_the_rank_in_its_heading() {
    let (mut core, now) = ready_core();
    feed_list(&mut core, "Quiet Harbor Lanterns", "Top_Dog", now);
    let opened = core.handle(
        super::panel::member_press("open:members", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    );
    let shown = super::panel::text(super::panel::panel_of(&opened));
    assert!(shown.contains("**Top\\_Dog**\n"), "{shown}");
}

// Steve is an unlinked member of the rank Top_Dog, and the member list is read.
fn top_dog_core() -> (Core, Instant) {
    let (mut core, now) = ready_core_with((
        settings().with_lookups(false),
        Kept {
            player_names: super::player_links::directory_knows(&["Steve"]),
            ..Kept::default()
        },
    ));
    let later = super::member_list::read_list(
        &mut core,
        super::members_page::list_of(vec![
            line("                             -- Top_Dog --"),
            super::members_page::listed("[VIP] Steve ●  ", &[true]),
        ]),
        now,
    );
    (core, later)
}

#[test]
fn the_list_card_the_member_card_and_the_link_review_escape_the_rank() {
    let (mut core, now) = top_dog_core();
    let listed = core.handle(slash("list", 9, "t1"), now);
    assert!(shows(&listed, "**Top\\_Dog** · 1\n"), "{listed:?}");

    let press = |control: &str, values: &[&str], token: &str| {
        super::panel::member_press(control, values, &[ADMIN_ROLE], false, token)
    };
    core.handle(press("open:members", &[], "t2"), now);
    let card = core.handle(press("cfg:900:members:card", &[STEVE.as_str()], "b1"), now);
    let shown = super::panel::text(super::panel::panel_of(&card));
    assert!(shown.contains("Rank **Top\\_Dog**"), "{shown}");

    core.handle(press("open:link_members", &[], "t3"), now);
    let review = core.handle(press("cfg:900:link_members:review", &[], "b2"), now);
    let shown = super::panel::text(super::panel::panel_of(&review));
    assert!(shown.contains("Rank **Top\\_Dog**"), "{shown}");
}
