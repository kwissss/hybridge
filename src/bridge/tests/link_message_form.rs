// What Link my account on the link message does.
use super::accounts::{code_of, link_slash};
use super::guild_key_refusals::{OUTSIDE, refused};
use super::guild_keys::{ONLY_MEMBERS, keys, sent, steve_in_the_guild};
use super::members_page::fetches;
use super::next_rank_promotions::failed;
use super::player_links::{directory_knows, link, mojang, named, press};
use super::*;

const LINK: &str = "link-message:link";
const FORM: &str = "link-message:name";
const PLAYER: Fetch = Fetch::Player(POLARBLUNK);
const NEXT_READ: &str = "Hybridge can read the profile again <t:1700000302:R>.";

pub(super) fn form(name: &str) -> Event {
    Event::Press(Press {
        kind: PressKind::Form,
        values: vec![name.into()],
        ..control_press(interaction("f1"), FORM)
    })
}

fn deferred() -> Action {
    Action::Respond {
        interaction: interaction("f1"),
        response: Response::Deferred { ephemeral: true },
    }
}

// The answer to the form.
fn answered(actions: &[Action]) -> &Card {
    let mut cards = actions.iter().filter_map(|action| match action {
        Action::EditResponse { interaction, card } if interaction.token == "f1" => Some(card),
        _ => None,
    });
    let card = cards.next().expect("an answer to the form");
    assert_eq!(cards.next(), None, "one answer");
    card
}

// The answer with a code, whose text has {code} in the place of the code.
fn assert_code(actions: &[Action], text: &str) -> String {
    let card = answered(actions);
    let shown = card_text(card);
    let start = shown.find("!link ").expect("a code") + 6;
    let code = shown[start..start + 6].to_string();
    assert_eq!(
        *card,
        answer("Link", &text.replace("{code}", &code), YELLOW)
    );
    code
}

fn knows_polarblunk() -> Kept {
    Kept {
        player_names: directory_knows(&["PolarBlunk"]),
        ..Kept::default()
    }
}

const TYPE_IT: &str =
    "Type `!link {code}` in guild chat within 10 minutes to link your Minecraft account.";

fn links(core: &mut Core, code: &str, now: Instant) -> Vec<Action> {
    let typed = format!("Guild > [VIP] Steve [Member]: !link {code}");
    let mut linked = core.handle(line(&typed), now);
    linked.extend(core.handle(mojang("Steve"), now));
    linked
}

#[test]
fn without_a_key_link_my_account_gives_a_code_at_once() {
    let (mut core, now) = ready_core_with(settings().with_lookups(false));
    let given = core.handle(press(LINK, 7), now);
    let code = code_of(&given);
    assert_eq!(
        given,
        [Action::Respond {
            interaction: interaction("b1"),
            response: Response::PrivateCard(answer(
                "Link",
                &TYPE_IT.replace("{code}", &code),
                YELLOW
            )),
        }]
    );
    let saved = Action::Save(Part::Links(vec![link(7, "Steve")]));
    let linked = links(&mut core, &code, now);
    assert!(linked.contains(&saved), "{linked:?}");
}

#[test]
fn with_a_key_link_my_account_asks_for_the_minecraft_name() {
    let linked = Kept {
        links: vec![link(7, "PolarBlunk")],
        ..knows_polarblunk()
    };
    for (settings, kept) in [
        (keys(true, false), Kept::default()),
        (keys(false, true), Kept::default()),
        (keys(true, false), linked),
    ] {
        let (mut core, now) = ready_core_with((settings, kept));
        assert_eq!(
            core.handle(press(LINK, 7), now),
            [Action::Respond {
                interaction: interaction("b1"),
                response: Response::Modal {
                    id: FORM.into(),
                    title: "Link your account".into(),
                    label: "Minecraft name".into(),
                    description: "Hybridge checks your Hypixel profile for your Discord name."
                        .into(),
                },
            }]
        );
    }
}

#[test]
fn a_profile_that_names_the_member_links_them() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(form(" PolarBlunk "), now),
        [
            deferred(),
            Action::Fetch(Fetch::UuidOfName("polarblunk".into())),
        ]
    );
    core.handle(mojang("PolarBlunk"), now);
    let actions = core.handle(fetched(PLAYER, &named(Some("alice"))), now);
    assert_eq!(
        *answered(&actions),
        answer("Link", "You are linked to PolarBlunk.", GREEN)
    );
    let saved = Action::Save(Part::Links(vec![link(7, "PolarBlunk")]));
    assert!(actions.contains(&saved), "{actions:?}");
}

#[test]
fn a_profile_that_does_not_name_the_member_gives_the_reason_the_next_read_and_a_code() {
    let cases = [
        (
            Some("bob"),
            "PolarBlunk's Hypixel profile names another Discord account.",
        ),
        (
            None,
            "PolarBlunk's Hypixel profile names no Discord account. Set it in the game in the profile menu under Social Media.",
        ),
    ];
    for (discord, why) in cases {
        let (mut core, now) = ready_core_with(knows_polarblunk());
        core.handle(form("PolarBlunk"), now);
        let actions = core.handle(fetched(PLAYER, &named(discord)), now);
        let code = assert_code(&actions, &format!("{why} {NEXT_READ}\n{TYPE_IT}"));
        let linked = links(&mut core, &code, now);
        assert_eq!(
            *answered(&linked),
            answer("Link", "You are linked to Steve.", GREEN)
        );
    }
}

#[test]
fn a_linked_member_gets_a_code_that_switches_their_link() {
    let kept = Kept {
        links: vec![link(7, "PolarBlunk")],
        ..knows_polarblunk()
    };
    let (mut core, now) = ready_core_with(kept);
    core.handle(form("PolarBlunk"), now);
    let actions = core.handle(fetched(PLAYER, &named(Some("bob"))), now);
    let text = format!(
        "PolarBlunk's Hypixel profile names another Discord account. {NEXT_READ}\nYou're linked to PolarBlunk. To link another account instead, type `!link {{code}}` in guild chat within 10 minutes."
    );
    let code = assert_code(&actions, &text);
    let saved = Action::Save(Part::Links(vec![link(7, "Steve")]));
    let linked = links(&mut core, &code, now);
    assert!(linked.contains(&saved), "{linked:?}");
}

#[test]
fn a_lookup_that_hypixel_or_mojang_does_not_answer_gives_the_failure_and_a_code() {
    let uuid = Fetch::UuidOfName("polarblunk".into());
    for (kept, fetch, failure) in [
        (
            knows_polarblunk(),
            PLAYER,
            "The Hypixel API is not available. Try again later.",
        ),
        (
            Kept::default(),
            uuid,
            "The Mojang API is not available. Try again later.",
        ),
    ] {
        let (mut core, now) = ready_core_with(kept);
        core.handle(form("PolarBlunk"), now);
        let actions = core.handle(failed(&fetch), now);
        assert_code(&actions, &format!("{failure}\n{TYPE_IT}"));
    }
}

#[test]
fn a_limit_of_hypixel_or_mojang_gives_its_text_and_a_code_at_once() {
    let uuid = Fetch::UuidOfName("polarblunk".into());
    for (kept, fetch, limited, source) in [
        (
            knows_polarblunk(),
            PLAYER,
            request_limits::throttled(PLAYER, 240),
            "Hypixel",
        ),
        (
            Kept::default(),
            uuid.clone(),
            mojang_limits::limit(uuid, 240),
            "Mojang",
        ),
    ] {
        let (mut core, now) = ready_core_with(kept);
        let at = |seconds| now + Duration::from_secs(seconds);
        core.handle(form("PolarBlunk"), now);
        let actions = core.handle(limited, now);
        let text = format!("{source} limits the bridge right now. Try again in 4m.\n{TYPE_IT}");
        assert_code(&actions, &text);
        assert_eq!(core.handle(Event::Tick, at(240)), [], "{source}");
        let again = core.handle(form("PolarBlunk"), at(240));
        assert_eq!(fetches(&again), [&fetch], "{source}");
    }
}

#[test]
fn a_player_whom_the_guild_key_does_not_read_gets_a_code_that_works_only_for_members() {
    let text = format!("{ONLY_MEMBERS}\n{TYPE_IT} The code works only for guild members.");
    // The member list shows that PolarBlunk is outside the guild.
    let (mut core, now) = steve_in_the_guild(keys(false, true));
    let actions = core.handle(form("PolarBlunk"), now);
    assert_eq!(sent(&actions), []);
    assert_code(&actions, &text);
    // Without a list, only Hypixel tells.
    let (mut core, now) = ready_core_with((keys(false, true), knows_polarblunk()));
    let asked = core.handle(form("PolarBlunk"), now);
    assert_eq!(sent(&asked), [(PLAYER, HypixelKey::Guild)]);
    let actions = core.handle(refused(PLAYER, OUTSIDE), now);
    assert_code(&actions, &text);
}

#[test]
fn a_name_that_is_invalid_or_that_no_player_has_gives_only_the_failure() {
    let (mut core, now) = ready_core();
    core.handle(form("Steve"), now);
    let unknown = core.handle(no_player("steve"), now);
    assert_eq!(
        *answered(&unknown),
        answer("Link", "No player is named Steve.", RED)
    );
    let invalid = core.handle(form("not a name"), now + Duration::from_secs(3));
    assert_eq!(
        *answered(&invalid),
        answer("Link", "That is not a valid player name.", RED)
    );
}

// Member 7 runs /link.
fn typed(arguments: &[&str]) -> Event {
    link_slash(7, "t1", arguments)
}

fn wait_in(token: &str) -> [Action; 1] {
    [Action::Respond {
        interaction: interaction(token),
        response: Response::PrivateCard(answer(
            "Link",
            "Wait a few seconds before you use /link again.",
            RED,
        )),
    }]
}

#[test]
fn the_form_and_link_share_a_wait_that_a_failed_read_does_not_end() {
    let player = || typed(&["PolarBlunk"]);
    let by_form = || form("PolarBlunk");
    for (first, name) in [(by_form(), "the form"), (player(), "/link")] {
        let (mut core, now) = ready_core_with(knows_polarblunk());
        let asked = core.handle(first, now);
        assert_eq!(fetches(&asked), [&PLAYER], "{name}");
        core.handle(failed(&PLAYER), now);
        let early = now + Duration::from_secs(2);
        assert_eq!(core.handle(by_form(), early), wait_in("f1"), "{name}");
        assert_eq!(core.handle(player(), early), wait_in("t1"), "{name}");
        let later = now + Duration::from_secs(3);
        let again = core.handle(by_form(), later);
        assert_eq!(fetches(&again), [&PLAYER], "{name}");
    }
}

#[test]
fn the_wait_of_the_form_refuses_no_press_and_no_code() {
    let (mut core, now) = ready_core_with(knows_polarblunk());
    let opens = |actions: &[Action]| {
        matches!(
            actions,
            [Action::Respond {
                response: Response::Modal { .. },
                ..
            }]
        )
    };
    assert!(opens(&core.handle(press(LINK, 7), now)));
    // The press started no wait.
    let asked = core.handle(form("PolarBlunk"), now);
    assert_eq!(fetches(&asked), [&PLAYER]);
    core.handle(failed(&PLAYER), now);
    assert!(opens(&core.handle(press(LINK, 7), now)));
    for _ in 0..2 {
        code_of(&core.handle(typed(&[]), now));
    }

    let (mut core, now) = ready_core_with(settings().with_lookups(false));
    for _ in 0..2 {
        code_of(&core.handle(press(LINK, 7), now));
    }
}
