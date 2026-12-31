use super::joining_page::private_text;
use super::panel::{PANEL, member_press, panel_of, panel_press, text};
use super::player_links::MOJANG_STEVE;
use super::setting_entries::audits;
use super::*;

const JOINED: &str = "[VIP] Steve joined the guild!";

fn welcome_on() -> Settings {
    settings().with_welcome(true)
}

#[test]
fn a_player_who_joins_gets_the_welcome_message_in_guild_chat() {
    let (mut core, now) = connected_core_with(welcome_on());
    assert_eq!(
        sends(core.handle(line(JOINED), now)),
        [Action::SendInGame("gc Welcome to the guild, Steve!".into())]
    );
}

#[test]
fn the_welcome_message_reaches_the_game_without_section_signs_or_control_characters() {
    let template = "§aHi\u{0} {player},\nhave fun";
    let (mut core, now) = connected_core_with(welcome_on().with_welcome_template(template.into()));
    assert_eq!(
        sends(core.handle(line(JOINED), now)),
        [Action::SendInGame("gc aHi Steve, have fun".into())]
    );
}

#[test]
fn the_welcome_message_is_off_by_default() {
    let (mut core, now) = connected_core();
    assert_eq!(sends(core.handle(line(JOINED), now)), []);
}

fn banned(uuid: PlayerUuid) -> Ban {
    Ban {
        uuid,
        reason: "griefing".into(),
        officer: NonZeroU64::new(5).unwrap(),
        at: std::time::UNIX_EPOCH,
        until: None,
        left_to_officer: false,
        accounts: [].into(),
    }
}

#[test]
fn only_a_player_who_is_not_banned_gets_the_welcome_message() {
    let steve = || fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
    let (mut core, now) = connected_core_with((
        welcome_on(),
        Kept {
            bans: vec![banned(POLARBLUNK)],
            ..Kept::default()
        },
    ));
    core.handle(line(JOINED), now);
    assert_eq!(
        sends(core.handle(steve(), now)),
        [Action::SendInGame("gc Welcome to the guild, Steve!".into())]
    );
    let (mut core, now) = connected_core_with((
        welcome_on(),
        Kept {
            bans: vec![banned(STEVE)],
            ..Kept::default()
        },
    ));
    core.handle(line(JOINED), now);
    let actions = core.handle(steve(), now);
    assert!(
        actions.contains(&Action::SendInGame(format!("g kick {STEVE} griefing"))),
        "{actions:?}"
    );
    assert!(
        !actions.iter().any(|action| matches!(
            action,
            Action::SendInGame(line) if line.starts_with("gc ")
        )),
        "{actions:?}"
    );
}

#[test]
fn the_bridge_account_does_not_welcome_itself() {
    let (mut core, now) = ready_core_with(welcome_on());
    let sent = sends(core.handle(line("[MVP+] TIDEWATERRRRRRRR joined the guild!"), now));
    assert!(
        !sent
            .iter()
            .any(|action| matches!(action, Action::SendInGame(line) if line.starts_with("gc "))),
        "{sent:?}"
    );
}

#[test]
fn an_admin_turns_the_welcome_message_on_and_writes_it_in_config() {
    let (mut core, now) = ready_core();
    core.handle(
        member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let actions = core.handle(panel_press("toggle:joining.welcome", &[], "b1"), now);
    assert_eq!(
        audits(&actions),
        ["Welcome message · Members › Joining\n**Before:** off\n**After:** on"]
    );
    let shown = text(panel_of(&actions));
    assert!(shown.contains("**↳ Welcome message**"), "{shown}");
    assert!(
        shown.contains("`Welcome to the guild, {player}!`"),
        "{shown}"
    );
    let form = core.handle(panel_press("form:joining.welcome_template", &[], "b2"), now);
    assert_eq!(
        form,
        [Action::PanelRespond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b2".into(),
            },
            response: PanelResponse::Form {
                id: format!("cfg:{PANEL}:text:joining.welcome_template"),
                title: "Welcome message".into(),
                fields: vec![FormField {
                    label: "{player} becomes the player's name".into(),
                    value: "Welcome to the guild, {player}!".into(),
                    long: true,
                    max_length: 252,
                    required: true,
                }],
            },
        }]
    );
    let actions = core.handle(
        panel_press(
            "text:joining.welcome_template",
            &[" Hi {player}, have fun "],
            "b3",
        ),
        now,
    );
    assert_eq!(
        audits(&actions),
        [
            "Welcome template · Members › Joining\n**Before:** `Welcome to the guild, {player}!`\n**After:** `Hi {player}, have fun`"
        ]
    );
    assert_eq!(
        sends(core.handle(line(JOINED), now)),
        [Action::SendInGame("gc Hi Steve, have fun".into())]
    );
}

#[test]
fn config_refuses_a_welcome_message_that_does_not_fit_in_one_line() {
    let (mut core, now) = ready_core_with(welcome_on().with_filtered_words(vec!["x".into()]));
    core.handle(
        member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let set = |text: String| panel_press("text:joining.welcome_template", &[&text], "b1");
    // 16 + 236 = 252 bytes with a 16-character name, the most that fits after "gc ".
    let longest = format!("{{player}}{}", "a".repeat(236));
    let actions = core.handle(set(longest), now);
    assert_eq!(audits(&actions).len(), 1, "{actions:?}");
    let refused = core.handle(set(format!("{{player}}{}", "a".repeat(237))), now);
    assert_eq!(
        private_text(&refused),
        "The welcome message is too long for one line of guild chat. It fits 252 characters with a 16-character name, and this one has 253. Letters such as é count as more than one."
    );
    // 16 + 1 + 226 + 2 = 245 bytes, but [censored] for x makes it 254.
    let censored = format!("{{player}} {} x", "a".repeat(226));
    let refused = core.handle(set(censored), now);
    assert!(
        private_text(&refused).contains("and this one has 254."),
        "{refused:?}"
    );
    let refused = core.handle(set("   ".into()), now);
    assert_eq!(
        private_text(&refused),
        "Write the welcome message, with {player} for the player's name."
    );
}

// Without the UUID, Hybridge cannot tell whether the player is banned, so the officers decide.
#[test]
fn a_join_whose_ban_check_failed_gets_the_welcome_and_an_alert() {
    let (mut core, now) = connected_core_with((
        welcome_on(),
        Kept {
            bans: vec![banned(STEVE)],
            ..Kept::default()
        },
    ));
    assert_eq!(sends(core.handle(line(JOINED), now)), []);
    let actions = core.handle(no_player("steve"), now);
    let alert = super::expected_cards::alert(
        AlertKind::BanCheckFailed,
        "Hybridge could not check whether Steve is banned. No player is named Steve.",
        YELLOW,
    );
    assert!(actions.contains(&alert), "{actions:?}");
    assert_eq!(
        sends(actions),
        [Action::SendInGame("gc Welcome to the guild, Steve!".into())]
    );
}
