// The private answers about a link: the code, the link, a profile that does not link, and the hint.
use super::accounts::{code_of, link_slash};
use super::guild_keys::keys;
use super::head_emojis::{head, listed};
use super::link_message_form::form;
use super::members_page::fetches;
use super::player_links::{directory_knows, link, named, press};
use super::starting_cores::linked_steve;
use super::*;

const LINK_BUTTON: &str = "link-message:link";
const TRY_AGAIN: &str = "link-again:reason:8667ba71b85a4004af54457a9734eed7";
const TRY_AGAIN_OR_CODE: &str = "link-again:code:8667ba71b85a4004af54457a9734eed7";
const PLAYER: Fetch = Fetch::Player(STEVE);
const NO_NAME: &str = "Open your profile menu in the game, and add your Discord name under Social Media. Then press Try again.";
const OTHER_NAME: &str = "Change your Discord name in the profile menu in the game, under Social Media. Then press Try again.";

fn button(id: &str, label: &'static str, kind: ButtonKind) -> Button {
    Button {
        id: id.into(),
        label,
        kind,
        emoji: None,
        disabled: false,
    }
}

fn with_buttons(buttons: Vec<Button>, card: Card) -> Card {
    Card {
        buttons,
        undivided_buttons: true,
        ..card
    }
}

// The answer with a code, after the card with the reason for it.
pub(super) struct CodeCard<'a> {
    pub why: Card,
    pub prefix: &'a str,
    pub code: &'a str,
    // In seconds since 1970.
    pub expires: u64,
    pub only_members: bool,
}

impl CodeCard<'_> {
    pub(super) fn card(self) -> Card {
        let Self { prefix, code, .. } = self;
        let command = format!(
            "**Type this in the game to link your account:**\n```\n/gc {prefix}link {code}\n```"
        );
        let mut expires = format!("-# The code expires <t:{}:R>.", self.expires);
        if self.only_members {
            expires.push_str(" It works only for guild members.");
        }
        Card {
            sections: [self.why.sections, vec![command, expires]].concat(),
            ..with_buttons(self.why.buttons, sectioned(&[], YELLOW))
        }
    }
}

// The code expires 10 minutes after the ready core takes its first command.
pub(super) fn code_after(why: Card, code: &str) -> CodeCard<'_> {
    CodeCard {
        why,
        prefix: "!",
        code,
        expires: 1_700_000_602,
        only_members: false,
    }
}

pub(super) fn code_in(card: &Card) -> String {
    let text = shown_text(card);
    let start = text.find("!link ").expect("a code") + 6;
    text[start..start + 6].to_string()
}

// For an answer that gives a code without a reason.
pub(super) fn no_reason() -> Card {
    sectioned(&[], YELLOW)
}

pub(super) fn linked_card(name: &str) -> Card {
    sectioned(
        &[
            &format!("✅\u{2002}You are now linked to {name}."),
            "-# If this isn't your account, run `/unlink`.",
        ],
        GREEN,
    )
}

pub(super) fn linked_hint(name: &str) -> Card {
    with_buttons(
        vec![
            button("link-code", "Link another account", ButtonKind::Grey),
            button("unlink", "Unlink", ButtonKind::Red),
        ],
        sectioned(
            &[
                &format!("You are already linked to {name}."),
                "-# If you want to use another account, you don't have to unlink this one first.",
            ],
            GREEN,
        ),
    )
}

// With a Hypixel key, where the button asks for the Minecraft name.
pub(super) fn unlinked_hint() -> Card {
    hint_to_link("To link it, press Link my account. Then enter your Minecraft name.")
}

pub(super) fn hint_to_link(how: &str) -> Card {
    with_buttons(
        vec![button(LINK_BUTTON, "Link my account", ButtonKind::Grey)],
        sectioned(
            &[
                "**Your Discord account isn't linked to a Minecraft account yet.**",
                how,
            ],
            YELLOW,
        ),
    )
}

// What the button "Try again" gives when the profile still names somebody else.
#[derive(Clone, Copy)]
pub(super) enum Gives {
    Reason,
    Code,
}

fn try_again(gives: Gives, uuid: PlayerUuid) -> Vec<Button> {
    let gives = match gives {
        Gives::Reason => "reason",
        Gives::Code => "code",
    };
    vec![button(
        &format!("link-again:{gives}:{uuid}"),
        "Try again",
        ButtonKind::Grey,
    )]
}

// The Discord name is the one in the profile.
fn names(discord: Option<&str>) -> (&'static str, &'static str) {
    match discord {
        Some(_) => ("names another Discord account", OTHER_NAME),
        None => ("names no Discord account", NO_NAME),
    }
}

pub(super) fn mismatch(player: &str, discord: Option<&str>, gives: Gives) -> Card {
    let (text, how) = names(discord);
    let why = format!("❌\u{2002}**{player}'s Hypixel profile {text}.**");
    let uuid = player_links::uuid_for(player);
    with_buttons(try_again(gives, uuid), sectioned(&[&why, how], RED))
}

// The same before Hybridge can read the profile again.
pub(super) fn too_early(player: &str, discord: Option<&str>, gives: Gives, next: u64) -> Card {
    let (text, how) = names(discord);
    let wait =
        format!("⏳\u{2002}**Hybridge can read {player}'s Hypixel profile again <t:{next}:R>.**");
    let so_far = format!("So far, it {text}. {how}");
    let mut sections = vec![wait.as_str(), &so_far];
    if matches!(gives, Gives::Reason) {
        sections.push("-# Guild members can run `/link` without a name to link with a code now.");
    }
    let uuid = player_links::uuid_for(player);
    with_buttons(try_again(gives, uuid), sectioned(&sections, YELLOW))
}

// Member 7, whose Discord name is alice, runs /link Steve.
fn asks(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(link_slash(7, "t1", &["Steve"]), now)
}

// The one answer, as a new response or as the edit of a deferred one.
fn answered(actions: &[Action]) -> &Card {
    let cards: Vec<&Card> = (actions.iter())
        .filter_map(|action| match action {
            Action::EditResponse { card, .. }
            | Action::Respond {
                response: Response::PrivateCard(card),
                ..
            } => Some(card),
            _ => None,
        })
        .collect();
    assert_eq!(cards.len(), 1, "{actions:?}");
    cards[0]
}

fn links_of(actions: &[Action]) -> Option<&Vec<Link>> {
    actions.iter().find_map(|action| match action {
        Action::Save(Part::Links(links)) => Some(links),
        _ => None,
    })
}

// Hypixel's answer, whose body also goes into the player history.
fn reads(core: &mut Core, discord: Option<&str>, now: Instant) -> Vec<Action> {
    core.handle(fetched(PLAYER, &named(discord)), now)
}

fn at(now: Instant, seconds: u64) -> Instant {
    now + Duration::from_secs(seconds)
}

#[test]
fn a_code_shows_the_whole_command_and_when_it_expires() {
    let linked = || Kept {
        links: vec![link(7, "Steve")],
        ..knows_steve()
    };
    for (settings, kept, event, prefix) in [
        (
            keys(true, false),
            Kept::default(),
            link_slash(7, "t1", &[""]),
            "!",
        ),
        (
            keys(false, false),
            Kept::default(),
            link_slash(7, "t1", &[""]),
            "!",
        ),
        (
            keys(false, false),
            Kept::default(),
            press(LINK_BUTTON, 7),
            "!",
        ),
        (
            keys(true, false).with_command_prefix("?".into()),
            Kept::default(),
            link_slash(7, "t1", &[""]),
            "?",
        ),
        // A linked member asks for a code for another account.
        (keys(true, false), linked(), press("link-code", 7), "!"),
    ] {
        let (mut core, now) = ready_core_with((settings, kept));
        let given = core.handle(event, now);
        let text = shown_text(answered(&given));
        let typed = format!("/gc {prefix}link ");
        let start = text.find(&typed).expect("the command") + typed.len();
        let code = CodeCard {
            prefix,
            ..code_after(no_reason(), &text[start..start + 6])
        };
        assert_eq!(*answered(&given), code.card(), "{prefix}");
    }
}

#[test]
fn the_answer_with_the_code_changes_once_the_code_links() {
    let (mut core, now) = ready_core_with(knows_steve());
    core.handle(listed(&[(STEVE.as_str(), 77)]), now);
    let code = code_of(&core.handle(link_slash(7, "t1", &[""]), now));
    let linked = core.handle(line(&format!("Guild > [VIP] Steve: !link {code}")), now);
    let head = head(STEVE, 77).replace('\u{2002}', " ");
    assert_eq!(*answered(&linked), linked_card(&format!("{head}**Steve**")));
    assert_eq!(links_of(&linked), Some(&vec![link(7, "Steve")]));
}

#[test]
fn an_underscore_in_the_name_shows_as_typed() {
    let player = Fetch::Player(player_links::uuid_for("_Foo_"));
    let kept = || Kept {
        player_names: directory_knows(&["_Foo_"]),
        ..Kept::default()
    };
    let (mut core, now) = ready_core_with(kept());
    let code = code_of(&core.handle(link_slash(7, "t1", &[""]), now));
    let linked = core.handle(line(&format!("Guild > _Foo_: !link {code}")), now);
    assert_eq!(*answered(&linked), linked_card("**\\_Foo\\_**"));

    for (discord, sections) in [
        (Some("alice"), linked_card("**\\_Foo\\_**").sections),
        (
            None,
            vec![
                "❌\u{2002}**\\_Foo\\_'s Hypixel profile names no Discord account.**".into(),
                NO_NAME.into(),
            ],
        ),
    ] {
        let (mut core, now) = ready_core_with(kept());
        core.handle(link_slash(7, "t1", &["_Foo_"]), now);
        let read = core.handle(fetched(player.clone(), &named(discord)), now);
        assert_eq!(answered(&read).sections, sections);
    }

    let kept = Kept {
        links: vec![link(7, "_Foo_")],
        ..kept()
    };
    let (mut core, now) = ready_core_with(kept);
    let hint = core.handle(link_slash(7, "t1", &[""]), now);
    assert_eq!(
        answered(&hint).sections[0],
        "You are already linked to **\\_Foo\\_**."
    );
}

#[test]
fn a_profile_that_does_not_name_the_member_says_what_to_do_and_offers_another_try() {
    for discord in [None, Some("bob")] {
        let (mut core, now) = ready_core_with(knows_steve());
        asks(&mut core, now);
        let card = mismatch("Steve", discord, Gives::Reason);
        assert_eq!(*answered(&reads(&mut core, discord, now)), card);
    }
}

#[test]
fn try_again_links_once_the_profile_changed_and_names_the_time_before() {
    for discord in [None, Some("bob")] {
        let (mut core, now) = ready_core_with(knows_steve());
        asks(&mut core, now);
        reads(&mut core, discord, now);

        let early = core.handle(press(TRY_AGAIN, 7), at(now, 299));
        assert_eq!(fetches(&early), Vec::<&Fetch>::new());
        let card = too_early("Steve", discord, Gives::Reason, 1_700_000_302);
        assert_eq!(*answered(&early), card);

        let asked = core.handle(press(TRY_AGAIN, 7), at(now, 302));
        assert_eq!(
            asked[0],
            Action::Respond {
                interaction: interaction("b1"),
                response: Response::Deferred { ephemeral: true },
            }
        );
        assert_eq!(fetches(&asked), [&PLAYER]);
        let linked = reads(&mut core, Some("alice"), at(now, 303));
        assert_eq!(*answered(&linked), linked_card("**Steve**"));
        assert_eq!(links_of(&linked), Some(&vec![link(7, "Steve")]));
    }
}

#[test]
fn try_again_right_after_the_last_try_asks_for_a_few_seconds() {
    let (mut core, now) = ready_core_with(knows_steve());
    asks(&mut core, now);
    reads(&mut core, None, now);
    let early = core.handle(press(TRY_AGAIN, 7), at(now, 2));
    assert_eq!(*answered(&early), too_soon("link"));
}

// After a restart, the bridge knows neither the name of the player nor the last read.
#[test]
fn try_again_works_after_a_restart() {
    let name_of_steve = Fetch::NameOfUuid(STEVE);
    let (mut core, now) = ready_core();
    let asked = core.handle(press(TRY_AGAIN, 7), now);
    assert_eq!(fetches(&asked), [&name_of_steve]);
    let body = player_links::MOJANG_STEVE;
    let asked = core.handle(fetched(name_of_steve.clone(), body), now);
    assert_eq!(fetches(&asked), [&PLAYER]);
    assert_eq!(
        *answered(&reads(&mut core, None, now)),
        mismatch("Steve", None, Gives::Reason)
    );

    let unavailable = "The Mojang API is not available. Try again later.";
    let limited = "Mojang limits the bridge right now. Try again in 4m.";
    for (answer, text) in [
        (
            fetched_with_limit(name_of_steve.clone(), 503, "", None),
            unavailable,
        ),
        (mojang_limits::limit(name_of_steve.clone(), 240), limited),
    ] {
        let (mut core, now) = ready_core();
        core.handle(press(TRY_AGAIN, 7), now);
        assert_eq!(*answered(&core.handle(answer, now)), refused_card(text));
    }

    // The host took the key away.
    let (mut core, now) = ready_core_with(keys(false, false));
    let refused = core.handle(press(TRY_AGAIN, 7), now);
    assert_eq!(
        *answered(&refused),
        refused_card(
            "Linking by Hypixel profile needs a Hypixel key. Run `/link` without a name to get a code instead."
        )
    );
}

#[test]
fn try_again_acts_for_whoever_presses_it() {
    let (mut core, now) = ready_core_with(knows_steve());
    asks(&mut core, now);
    reads(&mut core, None, now);
    let Event::Press(mut pressed) = press(TRY_AGAIN, 8) else {
        unreachable!();
    };
    pressed.username = "bob".into();
    let later = at(now, 300);
    assert_eq!(
        fetches(&core.handle(Event::Press(pressed), later)),
        [&PLAYER]
    );
    let linked = reads(&mut core, Some("bob"), later);
    assert_eq!(links_of(&linked), Some(&vec![link(8, "Steve")]));
}

// For a linked member, /link without a name shows the link, and its button gives the code.
#[test]
fn the_way_to_a_code_names_the_button_for_a_linked_member() {
    let (mut core, now) = ready_core_with(linked_steve());
    let asked = || link_slash(9, "t1", &["Steve"]);
    core.handle(asked(), now);
    reads(&mut core, None, now);
    let early = core.handle(asked(), at(now, 60));
    assert_eq!(
        answered(&early).sections[2],
        "-# Guild members can run `/link` without a name and press Link another account to link with a code now."
    );

    let (mut core, now) = ready_core_with((keys(false, false), linked_steve()));
    assert_eq!(
        *answered(&core.handle(asked(), now)),
        refused_card(
            "Linking by Hypixel profile needs a Hypixel key. Run `/link` without a name and press Link another account to get a code instead."
        )
    );
}

// The form of the link message gives a code as the way out.
#[test]
fn the_form_gives_the_code_after_the_reason_also_after_try_again() {
    let (mut core, now) = ready_core_with(knows_steve());
    core.handle(form("Steve"), now);
    let failed = reads(&mut core, None, now);
    let why = mismatch("Steve", None, Gives::Code);
    let code = code_in(answered(&failed));
    assert_eq!(*answered(&failed), code_after(why, &code).card());

    let early = core.handle(press(TRY_AGAIN_OR_CODE, 7), at(now, 60));
    let why = too_early("Steve", None, Gives::Code, 1_700_000_302);
    let code = code_in(answered(&early));
    let expected = CodeCard {
        expires: 1_700_000_662,
        ..code_after(why, &code)
    };
    assert_eq!(*answered(&early), expected.card());
}

#[test]
fn a_linked_member_sees_the_link_and_the_next_steps() {
    let hint = linked_hint("**Steve**");
    let (mut core, now) = ready_core_with(linked_steve());
    let public = core.handle(discord("Alice", "!link"), now);
    let reply = Action::Reply {
        channel: GUILD_CHANNEL,
        message: MESSAGE_ID,
        card: hint.clone(),
    };
    assert!(public.contains(&reply), "{public:?}");
    let private = core.handle(link_slash(9, "t1", &[""]), now);
    assert_eq!(private, [super::reply("t1", hint, true)]);
}

#[test]
fn an_unlinked_member_gets_the_button_of_the_link_message() {
    let gives_code = hint_to_link("To link it, press Link my account.");
    for (settings, card, asks_name) in [
        (keys(true, false), unlinked_hint(), true),
        (keys(false, true), unlinked_hint(), true),
        (keys(false, false), gives_code, false),
    ] {
        let (mut core, now) = ready_core_with(settings);
        let actions = core.handle(discord("Alice", "!link"), now);
        let reply = Action::Reply {
            channel: GUILD_CHANNEL,
            message: MESSAGE_ID,
            card,
        };
        assert!(actions.contains(&reply), "{actions:?}");
        let pressed = core.handle(press(LINK_BUTTON, 7), now);
        let form = matches!(
            pressed.as_slice(),
            [Action::Respond {
                response: Response::Modal { .. },
                ..
            }]
        );
        assert_eq!(form, asks_name, "{pressed:?}");
    }
}

#[test]
fn a_player_whom_mojang_does_not_know_gives_the_reason_without_another_try() {
    let (mut core, now) = ready_core();
    asks(&mut core, now);
    assert_eq!(
        *answered(&core.handle(no_player("steve"), now)),
        refused_card("No player is named Steve.")
    );
}
