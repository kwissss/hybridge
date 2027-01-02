// A mention of a linked Discord member in place of a player's name, in the commands that anyone can
// run.
use super::bans::ban;
use super::escaped_officer_names::admin_slash;
use super::guild_of::NO_GUILD;
use super::inactivity::confirmed;
use super::live_answers::told;
use super::me_in_commands::game_line;
use super::members_page::fetches;
use super::moderation::{
    officer_slash, refused, refused_officer, refused_with, said, slash_interaction,
};
use super::player_links::directory_knows;
use super::player_links::link;
use super::seen::{HIDDEN, OFFLINE};
use super::*;

// Member 7 is linked to Steve, and member 8 has no link. Alex has the name Steve since then, so a
// lookup by the name finds Alex.
fn linked() -> Kept {
    let mut kept = Kept {
        links: vec![link(7, "Steve")],
        ..knows_steve()
    };
    kept.player_names.push(PlayerName {
        uuid: ALEX,
        name: "Steve".into(),
        at: wall(1),
    });
    kept
}

// Alice writes it in the guild channel, and Discord names the members that she mentions.
pub(super) fn mentions(content: &str, names: &[(u64, &str)]) -> Event {
    let mut asked = message(content);
    asked.names.users = (names.iter())
        .map(|(member, name)| (*member, (*name).into()))
        .collect();
    Event::DiscordMessage(Box::new(asked))
}

#[test]
fn a_mention_looks_up_the_linked_player_by_uuid() {
    let farming =
        "Farming level for Steve (Apple): 87 | Total XP: 637,484,361 | Overflow XP: 525,811,936";
    let sack = "Steve (Apple) has 1,204,331 Mithril in sacks.";
    for (command, expected) in [
        ("!skills <@7> farming", farming),
        ("!skills <@!7> farming", farming),
        ("!skills <@7>! farming", farming),
        ("!skills <@!7>... farming", farming),
        ("!sack <@7> Mithril", sack),
        (
            "!collection <@7> Mithril",
            "Steve (Apple) has 6,075,164 Mithril.",
        ),
        (
            "!f7 <@7>",
            "F7 data for Steve (Apple): Completions: 1,543 | Fastest time: 3m 43s | Fastest time \
             (S): 3m 51s | Fastest time (S+): 3m 43s",
        ),
        (
            "!coleweight <@7>...",
            "Steve (Banana) has 728 Coleweight (#17,745, top 13.33%).",
        ),
        ("!dice stats <@7>", "Steve has no dice rolls yet."),
    ] {
        assert_eq!(
            game_line(linked(), mentions(command, &[(7, "Zed")])),
            expected,
            "{command}"
        );
    }
}

#[test]
fn seen_and_guildof_take_a_mention() {
    let (mut core, now) = settled_core_with(linked());
    let actions = seen::run(
        &mut core,
        mentions("!seen <@7>", &[(7, "Zed")]),
        OFFLINE,
        HIDDEN,
        now,
    );
    assert_eq!(
        told(shown_over_time(&mut core, actions, now)).0,
        "gc Steve hides their online status on Hypixel."
    );
    let (mut core, now) = settled_core_with(linked());
    let mut actions = core.handle(mentions("!guildof <@7>", &[(7, "Zed")]), now);
    actions.extend(core.handle(fetched(Fetch::GuildOf(STEVE), NO_GUILD), now));
    assert_eq!(
        told(shown_over_time(&mut core, actions, now)).0,
        "gc Steve is in no guild."
    );
}

// A bot has no link either.
#[test]
fn a_mention_of_a_member_without_a_link_says_so_with_the_name_that_they_show() {
    let settings = || settings().with_filtered_words(vec!["badword".into()]);
    for (name, shown) in [
        (Some("Zed"), "Zed"),
        (Some("Zed badword: x|y"), "Zed [censored]:x y"),
        (Some("Zed:"), "Zed"),
        (Some("https://example.com"), "This Discord member"),
        (None, "This Discord member"),
    ] {
        let names: Vec<(u64, &str)> = name.into_iter().map(|name| (8, name)).collect();
        for command in ["!skills <@8>", "!seen <@!8>", "!boop <@8>", "!f7 <@8>"] {
            let (mut core, now) = settled_core_with((settings(), linked()));
            let actions = core.handle(mentions(command, &names), now);
            assert_eq!(
                told(shown_over_time(&mut core, actions, now)).0,
                format!(
                    "gc {shown} has no linked Minecraft account. Type their Minecraft name instead."
                ),
                "{command} {name:?}"
            );
        }
    }
}

#[test]
fn a_mention_of_a_member_without_a_link_starts_the_cooldown() {
    let (mut core, now) = settled_core_with(linked());
    let mut actions = core.handle(mentions("!skills <@8>", &[]), now);
    actions.extend(core.handle(mentions("!skills <@8> farming", &[]), now));
    assert_eq!(
        sends(shown_over_time(&mut core, actions, now)),
        [
            gc("Alice: !skills @unknown"),
            gc(
                "This Discord member has no linked Minecraft account. Type their Minecraft name \
                 instead."
            ),
            gc("Alice: !skills @unknown farming"),
        ]
    );
}

#[test]
fn a_mention_among_the_options_of_pick_stays_as_it_is() {
    let (mut core, now) = settled_core_with(linked());
    let actions = core.handle(mentions("!pick <@7> <@8>", &[(7, "Zed"), (8, "Yan")]), now);
    assert_eq!(
        told(shown_over_time(&mut core, actions, now)).0,
        "gc Alice, I pick @Zed."
    );
}

#[test]
fn a_mention_that_a_player_types_in_the_game_is_no_name() {
    let (mut core, now) = settled_core_with(linked());
    let actions = core.handle(fun::steve_types("!skills <@7>"), now);
    assert_eq!(
        told(shown_over_time(&mut core, actions, now)).0,
        "gc That is not a valid player name."
    );
}

// Member 7 is the officer or admin of these commands.
fn staffs() -> Kept {
    let mut kept = linked();
    kept.links.push(link(9, "Bob"));
    kept.player_names.extend(directory_knows(&["Bob"]));
    kept
}

fn notice(member: u64) -> InactivityNotice {
    InactivityNotice {
        member: NonZeroU64::new(member).unwrap(),
        reason: "vacation".into(),
        until: wall(86_400),
    }
}

fn done(title: &str, text: &str) -> Action {
    answered(answer(title, text, GREEN))
}

fn answered(card: Card) -> Action {
    Action::Respond {
        interaction: slash_interaction("t1"),
        response: Response::PrivateCard(card),
    }
}

#[test]
fn unban_back_and_unlink_take_a_mention_without_a_lookup_of_the_name() {
    let kept = || Kept {
        bans: vec![ban("griefing", None)],
        inactivity_notices: vec![notice(7), notice(9)],
        ..staffs()
    };
    for (event, expected) in [
        (
            officer_slash("unban", &["<@!7>"], "t1"),
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::PrivateCard(said(
                    "Hybridge lifted the ban of **Steve**.",
                    GREEN,
                )),
            },
        ),
        (
            officer_slash("unban", &["<@9>"], "t1"),
            refused_officer("**Bob** is not banned."),
        ),
        (
            officer_slash("back", &["<@9>"], "t1"),
            answered(confirmed(
                link(9, "Bob").uuid,
                &[
                    "✅\u{2002}**Bob's inactivity notice ended.**",
                    "-# Was set until <t:1700086400:f>",
                ],
            )),
        ),
        (
            officer_slash("back", &["<@7>"], "t1"),
            answered(confirmed(
                link(7, "Steve").uuid,
                &["✅\u{2002}**Your inactivity notice ended.**\nWelcome back!"],
            )),
        ),
        (
            admin_slash("unlink", &["<@9>"], "t1"),
            done("Unlink", "The link to Bob is removed."),
        ),
    ] {
        let (mut core, now) = settled_core_with(kept());
        let label = format!("{event:?}");
        let actions = core.handle(event, now);
        assert_eq!(actions[0], expected, "{label}");
        assert_eq!(fetches(&actions), Vec::<&Fetch>::new());
    }
}

#[test]
fn unlink_by_mention_removes_only_the_link_of_that_member() {
    let (mut core, now) = settled_core_with(staffs());
    let actions = core.handle(admin_slash("unlink", &["<@9>"], "t1"), now);
    let saved = Action::Save(Part::Links(vec![link(7, "Steve")]));
    assert!(actions.contains(&saved), "{actions:?}");
}

#[test]
fn back_by_mention_of_a_member_without_a_notice_names_the_player() {
    let (mut core, now) = settled_core_with(staffs());
    let text = "Bob has no inactivity notice. Check the name, or see who is away on the Members \
                page.";
    assert_eq!(
        core.handle(officer_slash("back", &["<@9>"], "t1"), now),
        [refused_with(refused_card(text))]
    );
}

#[test]
fn unban_back_and_unlink_say_that_a_mentioned_member_has_no_link() {
    let text = "<@8> has no linked Minecraft account. Type their Minecraft name instead.";
    for (event, answer) in [
        (
            officer_slash("unban", &["<@8>"], "t1"),
            refused_officer(text),
        ),
        (
            officer_slash("back", &["<@!8>"], "t1"),
            refused("Back", text),
        ),
        (
            admin_slash("unlink", &["<@8>"], "t1"),
            refused("Unlink", text),
        ),
    ] {
        let (mut core, now) = settled_core_with(staffs());
        assert_eq!(core.handle(event, now), [answer]);
    }
}

#[test]
fn back_and_unlink_refuse_the_level_before_they_read_the_link() {
    let mut member = officer_slash("back", &["<@8>"], "t1");
    if let Event::SlashCommand(slash) = &mut member {
        slash.roles.clear();
    }
    let back = "Only officers can end another player's notice.";
    let unlink = "Only admins can unlink another member.";
    for (event, expected) in [
        (member, refused_with(refused_card(back))),
        (
            officer_slash("unlink", &["<@8>"], "t1"),
            refused("Unlink", unlink),
        ),
    ] {
        let (mut core, now) = settled_core_with(staffs());
        assert_eq!(core.handle(event, now), [expected]);
    }
}
