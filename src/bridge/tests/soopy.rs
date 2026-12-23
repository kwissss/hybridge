use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::panel::{open, panel_of, panel_press};
use super::*;

// captured 2026-12-23 from soopy.dev, for a public player.
const NETWORTH: &str = r#"{"success":true,"msg":"Refraction's networth: $198,384,237,223 (#50) [GBot:22816789]","raw":"Refraction's networth: $198,384,237,223 (#50)"}"#;
const MAYOR: &str = r#"{"success":true,"msg":"Current skyblock mayor is 4 perk Paul (Marauder | EZPZ | Benediction | Mythological Ritual) [GBot:71986686]","raw":"Current skyblock mayor is 4 perk Paul (Marauder | EZPZ | Benediction | Mythological Ritual)"}"#;
const UNKNOWN_COMMAND: &str = r#"{"success":false,"cause":"Unknown Command"}"#;

const NO_ANSWER: &str = "Soopy didn't answer. Try again later.";

fn soopy_on() -> Settings {
    settings().with_soopy_commands(true)
}

// Discord member 9, who writes in the bridge channel, is linked to Steve.
fn linked_steve() -> Kept {
    Kept {
        links: vec![auto_links::link(9, "Steve")],
        player_names: auto_links::directory_knows(&["Steve", "Alex"]),
        ..Kept::default()
    }
}

pub(super) fn soopy_core() -> (Core, Instant) {
    settled_core_with((soopy_on(), linked_steve()))
}

pub(super) fn steve_types(text: &str) -> Event {
    line(&format!("Guild > [VIP] Steve [Member]: {text}"))
}

fn alex_types(text: &str) -> Event {
    line(&format!("Guild > [VIP] Alex [Member]: {text}"))
}

fn soopy(user: &str, command: &str) -> Fetch {
    Fetch::Soopy {
        user: user.into(),
        command: command.into(),
    }
}

// The commands that went to Soopy, each as "user: command".
pub(super) fn asked(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Fetch(Fetch::Soopy { user, command }) => Some(format!("{user}: {command}")),
            _ => None,
        })
        .collect()
}

fn throttled(fetch: Fetch, retry_after: Option<Duration>) -> Event {
    Event::Fetched(Fetched {
        fetch,
        result: Ok(ApiResponse {
            status: 429,
            body: String::new(),
            rate_limit: None,
            retry_after,
        }),
    })
}

fn posts(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| matches!(action, Action::PostChat(_)))
        .collect()
}

#[test]
fn a_listed_command_asks_soopy_and_answers_in_its_chat_and_on_discord() {
    for (chat, tag, prefix, channel) in [
        ("Guild", "Member", "gc", GUILD_CHANNEL),
        ("Officer", "Officer", "oc", OFFICER_CHANNEL),
    ] {
        let (mut core, now) = soopy_core();
        let text = format!("{chat} > [VIP] Steve [{tag}]: -nw Refraction");
        let actions = core.handle(line(&text), now);
        assert_eq!(asked(&actions), ["Steve: nw Refraction"]);
        assert_eq!(sends(actions), []);
        let answered = core.handle(fetched(soopy("Steve", "nw Refraction"), NETWORTH), now);
        let expected = "Soopy: Refraction's networth: $198,384,237,223 (#50)";
        let echo = vec![embed("TIDEWATERRRRRRRR", GRAY, &[expected])];
        assert_eq!(posts(&answered), [&embeds_to(channel, echo)]);
        assert_eq!(
            sends_over_time(&mut core, answered, now),
            [Action::SendInGame(format!("{prefix} {expected}"))]
        );
    }
}

#[test]
fn discord_shows_the_answer_without_its_markdown() {
    let (mut core, now) = soopy_core();
    core.handle(steve_types("-nw _Foo_"), now);
    let body = r#"{"success":true,"raw":"_Foo_'s networth: **1** | <@7>"}"#;
    let answered = core.handle(fetched(soopy("Steve", "nw _Foo_"), body), now);
    let echo = r"Soopy: \_Foo\_'s networth: \*\*1\*\* \| \<\@7>";
    assert_eq!(
        posts(&answered),
        [&embeds_to(
            GUILD_CHANNEL,
            vec![embed("TIDEWATERRRRRRRR", GRAY, &[echo])]
        )]
    );
    assert_eq!(
        sends_over_time(&mut core, answered, now),
        [gc("Soopy: _Foo_'s networth: **1** | <@7>")]
    );
}

#[test]
fn nothing_goes_to_soopy_until_an_admin_turns_it_on() {
    for event in [
        || steve_types("-nw Refraction"),
        || discord("Alice", "-nw Refraction"),
    ] {
        let (mut core, now) = settled_core_with(linked_steve());
        let actions = core.handle(event(), now);
        assert_eq!(asked(&actions), [""; 0]);
        let (mut core, now) = soopy_core();
        let actions = core.handle(event(), now);
        assert_eq!(asked(&actions), ["Steve: nw Refraction"]);
    }
}

// The commands of the ticket, which https://soopy.dev/commands/list documents.
const LISTED: &str = "nw skills skilllevel skillaverage overflowskills overflowskillaverage \
    skill calcskill sblvl dungeon currdungeon classaverage secrets floorstats runstillcata \
    runstillclassaverage runstillclassaverageoverflow runstillclasslvl kuudra slayer dojo \
    faction bestiary trophyfishes hotm powder gemstones nucleus chevent collection sack \
    essence kills deaths pet weight bank ehp auctions bazzar lowestbin mayor nextmayor guild \
    guildof lbpos stathistory irlworth whatdoing timesinceapiupdated";

#[test]
fn only_the_listed_commands_and_their_aliases_run() {
    let aliases = [
        ("-networth", "nw"),
        ("-sl combat", "skilllevel combat"),
        ("-sa", "skillaverage"),
        ("-oskills", "overflowskills"),
        ("-osa", "overflowskillaverage"),
        ("-skyblocklevel", "sblvl"),
        ("-sblevel", "sblvl"),
        ("-catacombs", "dungeon"),
        ("-catacomb", "dungeon"),
        ("-cata", "dungeon"),
        ("-dungeonteam", "currdungeon"),
        ("-dungeonsteam", "currdungeon"),
        ("-ca", "classaverage"),
        (
            "-rtca Refraction 50 m7",
            "runstillclassaverage Refraction 50 m7",
        ),
        ("-rtcao", "runstillclassaverageoverflow"),
        ("-trophyfish", "trophyfishes"),
        ("-chevents", "chevent"),
        ("-coll", "collection"),
        ("-purse", "bank"),
        ("-coins", "bank"),
        ("-ah", "auctions"),
        ("-BZ  enchanted   diamond ", "bazzar enchanted diamond"),
        ("-bin hyperion", "lowestbin hyperion"),
        ("-stalk", "whatdoing"),
    ];
    let listed = (LISTED.split_whitespace()).map(|name| (format!("-{name}"), name));
    let rows = listed.chain(
        aliases
            .into_iter()
            .map(|(typed, command)| (typed.into(), command)),
    );
    for (typed, command) in rows {
        let (mut core, now) = soopy_core();
        let actions = core.handle(steve_types(&typed), now);
        assert_eq!(asked(&actions), [format!("Steve: {command}")], "{typed}");
    }
    for chat in [
        "-5 degrees",
        "- eggs",
        "- nw",
        "-",
        "-dance",
        "-math 2*2",
        "-google cats",
        "-define cat",
        "-video",
        "nw",
        "say -nw",
    ] {
        for event in [steve_types(chat), discord("Alice", chat)] {
            let (mut core, now) = soopy_core();
            let actions = core.handle(event, now);
            assert_eq!(asked(&actions), [""; 0], "{chat}");
        }
    }
}

#[test]
fn a_member_on_discord_asks_as_the_linked_player() {
    let (mut core, now) = soopy_core();
    let mut actions = core.handle(discord("Alice", "-mayor"), now);
    assert_eq!(asked(&actions), ["Steve: mayor"]);
    actions.extend(core.handle(fetched(soopy("Steve", "mayor"), MAYOR), now));
    // Hypixel would rewrite "EZPZ".
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: -mayor"),
            gc(
                "Soopy: Current skyblock mayor is 4 perk Paul (Marauder | EZP_Z | Benediction | Mythological Ritual)"
            ),
        ]
    );
}

#[test]
fn only_a_short_first_line_of_a_message_goes_to_soopy() {
    let long = "word ".repeat(30);
    for (text, expected) in [
        ("-nw\nsee you all later".to_string(), vec!["Steve: nw"]),
        (
            "-nw Refraction\r\nsee you".into(),
            vec!["Steve: nw Refraction"],
        ),
        (format!("-guild {long}"), vec![]),
    ] {
        let (mut core, now) = soopy_core();
        let actions = core.handle(discord("Alice", &text), now);
        assert_eq!(asked(&actions), expected, "{text:?}");
    }
}

#[test]
fn a_member_without_a_link_is_told_to_link() {
    let (mut core, now) = settled_core_with(soopy_on());
    let actions = core.handle(discord("Alice", "-nw Refraction"), now);
    assert_eq!(asked(&actions), [""; 0]);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: -nw Refraction"),
            gc("Link your Minecraft account with /link to use Soopy commands."),
        ]
    );
}

#[test]
fn a_muted_players_and_a_forwarded_command_do_not_run() {
    let muted = Kept {
        mutes: vec![(STEVE, Duration::from_secs(600))],
        ..linked_steve()
    };
    let (mut core, now) = settled_core_with((soopy_on(), muted));
    let actions = core.handle(discord("Alice", "-nw"), now);
    assert_eq!(asked(&actions), [""; 0]);
    let later = now + Duration::from_secs(601);
    let actions = core.handle(discord("Alice", "-nw"), later);
    assert_eq!(asked(&actions), ["Steve: nw"]);

    let (mut core, now) = soopy_core();
    let forwarded = Event::DiscordMessage(Box::new(DiscordMessage {
        forwarded: true,
        ..message("-nw")
    }));
    let actions = core.handle(forwarded, now);
    assert_eq!(asked(&actions), [""; 0]);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Alice: [forwarded] -nw")]
    );
}

// One player's Soopy commands share a cooldown, so nobody can send Soopy a burst of them.
#[test]
fn the_cooldown_holds_for_all_soopy_commands_of_a_player_and_after_a_failure() {
    let (mut core, now) = soopy_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    let first = core.handle(steve_types("-nw"), now);
    assert_eq!(asked(&first), ["Steve: nw"]);
    core.handle(fetched_with_limit(soopy("Steve", "nw"), 500, "", None), now);
    for typed in ["-nw", "-mayor"] {
        let refused = core.handle(steve_types(typed), at(9));
        assert_eq!(asked(&refused), [""; 0], "{typed}");
        assert_eq!(sends(refused), [], "{typed}");
    }
    let other = core.handle(alex_types("-nw"), at(9));
    assert_eq!(asked(&other), ["Alex: nw"]);
    let again = core.handle(steve_types("-mayor"), at(10));
    assert_eq!(asked(&again), ["Steve: mayor"]);
}

#[test]
fn a_filtered_word_in_an_answer_is_censored() {
    let settings = soopy_on().with_filtered_words(vec!["badword".into()]);
    let (mut core, now) = settled_core_with((settings, linked_steve()));
    core.handle(steve_types("-guildof Alex"), now);
    let body = r#"{"success":true,"raw":"Alex's guild: Badword"}"#;
    let answered = core.handle(fetched(soopy("Steve", "guildof Alex"), body), now);
    assert_eq!(
        sends_over_time(&mut core, answered, now),
        [gc("Soopy: Alex's guild: [censored]")]
    );
}

#[test]
fn a_failure_a_late_answer_and_a_refused_command_each_give_their_answer() {
    let fetch = || soopy("Steve", "nw");
    let status = |status, body| fetched_with_limit(fetch(), status, body, None);
    let late = Event::Fetched(Fetched {
        fetch: fetch(),
        result: Err("operation timed out".into()),
    });
    let cases = [
        ("a late answer", late, NO_ANSWER),
        ("a server error", status(502, "Bad Gateway"), NO_ANSWER),
        ("no JSON", status(200, "<html>"), NO_ANSWER),
        (
            "no text",
            status(200, r#"{"success":true,"raw":" \n"}"#),
            NO_ANSWER,
        ),
        (
            "a refused command",
            status(200, UNKNOWN_COMMAND),
            "Soopy: Unknown Command",
        ),
    ];
    for (label, event, expected) in cases {
        let (mut core, now) = soopy_core();
        core.handle(steve_types("-nw"), now);
        let answered = core.handle(event, now + Duration::from_secs(1));
        assert_eq!(
            sends_over_time(&mut core, answered, now + Duration::from_secs(1)),
            [gc(expected)],
            "{label}"
        );
    }
}

#[test]
fn no_request_goes_to_soopy_until_a_throttle_ends() {
    for (retry_after, wait) in [
        (Some(Duration::from_secs(120)), 120),
        (None, 60),
        (Some(Duration::MAX), 60),
    ] {
        let (mut core, now) = soopy_core();
        let at = |seconds| now + Duration::from_secs(seconds);
        core.handle(steve_types("-nw"), now);
        let refused = core.handle(throttled(soopy("Steve", "nw"), retry_after), now);
        assert_eq!(asked(&refused), [""; 0]);
        assert_eq!(
            sends_over_time(&mut core, refused, now),
            [gc(NO_ANSWER)],
            "{wait}"
        );
        let early = core.handle(alex_types("-nw"), at(wait - 1));
        assert_eq!(asked(&early), [""; 0], "{wait}");
        assert_eq!(sends(early), [gc(NO_ANSWER)], "{wait}");
        let after = core.handle(steve_types("-nw"), at(wait));
        assert_eq!(asked(&after), ["Steve: nw"], "{wait}");
    }
}

// The switch for commands in the game covers the Soopy commands there too.
#[test]
fn soopy_commands_in_the_game_need_the_switch_for_commands_in_the_game() {
    let (mut core, now) = settled_core_with((soopy_on().with_game_commands(false), linked_steve()));
    let actions = core.handle(steve_types("-nw"), now);
    assert_eq!(asked(&actions), [""; 0]);
    let actions = core.handle(discord("Alice", "-nw"), now);
    assert_eq!(asked(&actions), ["Steve: nw"]);
}

#[test]
fn a_soopy_command_does_not_run_while_the_bridge_account_cannot_speak() {
    for event in [|| steve_types("-nw"), || discord("Alice", "-nw")] {
        let (mut core, now) = soopy_core();
        core.handle(line("Your mute will expire in 6d 23h 59m"), now);
        let actions = core.handle(event(), now);
        assert_eq!(asked(&actions), [""; 0]);
        let (mut core, now) = soopy_core();
        assert_eq!(asked(&core.handle(event(), now)), ["Steve: nw"]);
    }
}

// A command prefix from before Soopy commands can be the default Soopy prefix.
#[test]
fn hybridges_own_command_wins_while_both_prefixes_are_the_same() {
    let settings = soopy_on().with_command_prefix("-".into());
    let (mut core, now) = settled_core_with((settings, linked_steve()));
    let own = core.handle(steve_types("-slayer Alex"), now);
    assert_eq!(asked(&own), [""; 0]);
    assert!(
        own.iter()
            .any(|action| matches!(action, Action::Fetch(Fetch::Profiles(_))))
    );
    let soopys = core.handle(steve_types("-nw"), now);
    assert_eq!(asked(&soopys), ["Steve: nw"]);
}

#[test]
fn the_soopy_prefix_is_never_the_command_prefix_while_soopy_is_on() {
    const SAME: &str = "The Soopy prefix and the command prefix can't be the same. Change one of \
                        them first.";
    let cases = [
        ("text:soopy.prefix", vec!["!"], settings(), true),
        ("text:soopy.prefix", vec!["."], settings(), false),
        ("text:commands.prefix", vec!["-"], soopy_on(), true),
        // Without Soopy commands, a guild can use any prefix.
        ("text:commands.prefix", vec!["-"], settings(), false),
        (
            "toggle:soopy.enabled",
            vec![],
            settings().with_command_prefix("-".into()),
            true,
        ),
        ("toggle:soopy.enabled", vec![], settings(), false),
        (
            "toggle:soopy.enabled",
            vec![],
            soopy_on().with_command_prefix("-".into()),
            false,
        ),
    ];
    for (control, values, start, refused) in cases {
        let (mut core, now) = ready_core_with(start);
        open(&mut core, now);
        let actions = core.handle(panel_press(control, &values, "b1"), now);
        let saved = (actions.iter()).any(|action| matches!(action, Action::SaveSetting(_)));
        let told = actions.iter().any(|action| {
            matches!(action, Action::Respond { response: Response::PrivateCard(card), .. }
                if card_text(card).contains(SAME))
        });
        assert_eq!(
            (saved, told),
            (!refused, refused),
            "{control} {values:?}: {actions:?}"
        );
    }
}

#[test]
fn the_messages_page_says_what_goes_to_soopy_above_the_prefix() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let page = core.handle(panel_press("area:messages", &[], "b1"), now);
    let text = super::panel::text(panel_of(&page));
    assert!(
        text.contains(
            "**Soopy commands**\nMore SkyBlock commands, such as nw. Player names go to soopy.dev."
        ),
        "{text}"
    );
    assert!(
        text.contains("**↳ Soopy prefix**\nFor Soopy commands: goes before each one in chat."),
        "{text}"
    );
}

fn help_card(settings: Settings) -> String {
    let (mut core, now) = ready_core_with(settings);
    let actions = core.handle(slash("help", 7, "t1"), now);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    card_text(card)
}

#[test]
fn help_lists_the_soopy_commands_apart_while_they_are_on() {
    assert!(!help_card(settings()).contains("Soopy"));
    let text = help_card(soopy_on().with_soopy_prefix("$$$$$".into()));
    let (own, soopys) = text.split_once("\n**From Soopy**\n").expect(&text);
    assert!(own.contains("`/logout`"), "{own}");
    assert!(
        soopys.starts_with(
            "Type `$$$$$` before one, such as `$$$$$nw`.\nnw (networth), skills, skilllevel (sl), "
        ),
        "{soopys}"
    );
    for name in LISTED.split_whitespace() {
        assert!(soopys.contains(name), "{name}: {soopys}");
    }
    // Discord allows 4000 characters of text in a card.
    assert!(text.chars().count() <= 4000, "{}", text.chars().count());

    let (mut core, now) = settled_core_with((soopy_on(), linked_steve()));
    let [Action::SendInGame(line)] = &sends(core.handle(steve_types("!help"), now))[..] else {
        panic!("no line");
    };
    assert!(
        line.ends_with(" and !back. Soopy commands start with -, such as -nw."),
        "{line}"
    );
}

fn answer_text() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        prop::sample::select(vec![
            "\n",
            "\r\n",
            "§c",
            "/g leave",
            "Guild > ",
            ": ",
            "ez",
            "1.2.3.4",
            "➩",
            "\u{0}",
            "Refraction's networth: ",
        ])
        .prop_map(String::from),
        any::<String>(),
        "[a-z ]{0,300}",
    ];
    prop::collection::vec(piece, 0..6).prop_map(|pieces| pieces.concat())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        ..ProptestConfig::with_failure_persistence(
            FileFailurePersistence::WithSource("proptest-regressions"),
        )
    })]

    #[test]
    fn any_answer_gives_one_safe_line_in_the_game(raw in answer_text(), success in any::<bool>()) {
        let (mut core, now) = soopy_core();
        core.handle(steve_types("-nw"), now);
        let key = if success { "raw" } else { "cause" };
        let body = serde_json::json!({ "success": success, key: raw }).to_string();
        let answered = core.handle(fetched(soopy("Steve", "nw"), &body), now);
        let sent = sends_over_time(&mut core, answered, now);
        let [Action::SendInGame(line)] = sent.as_slice() else {
            panic!("{sent:?}");
        };
        prop_assert!(
            line.starts_with("gc Soopy: ") || *line == format!("gc {NO_ANSWER}"),
            "{line:?}"
        );
        // Hypixel disconnects the account for a longer line, and for these characters.
        prop_assert!(line.len() <= 255, "{line:?}");
        prop_assert!(!line.contains(|c: char| c.is_control() || c == '§'), "{line:?}");
    }
}
