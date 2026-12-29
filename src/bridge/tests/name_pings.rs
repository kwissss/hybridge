use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::head_emojis::{head, listed as heads_listed, uploaded};
use super::members_page::{feed, list_of, listed};
use super::player_links::{directory_knows, link};
use super::*;

// Bob is in the guild without a link, and Alex has a link outside the guild. Two members have the
// names that Discord reads as everyone and here.
fn kept() -> Kept {
    Kept {
        links: vec![
            link(7, "Steve"),
            link(8, "Some_Player"),
            link(9, "Alex"),
            link(10, "Everyone"),
            link(11, "here"),
        ],
        player_names: directory_knows(&["Steve", "Some_Player", "Alex", "Bob", "Everyone", "here"]),
        ..Kept::default()
    }
}

fn pinging_core(settings: Settings) -> (Core, Instant) {
    let (mut core, now) = ready_core_with((settings, kept()));
    let mut rows = vec![line("                             -- Member --")];
    let names = ["Steve", "Some_Player", "Bob", "Everyone", "here"];
    rows.extend(names.map(|name| listed(&format!("{name} ●  "), &[true])));
    feed(&mut core, list_of(rows), now);
    (core, now)
}

fn chat_posts(actions: Vec<Action>) -> Vec<ChatPost> {
    let posts = actions.into_iter().filter_map(|action| match action {
        Action::PostChat(post)
        | Action::Post {
            post: Post::Chat(post),
            ..
        } => Some(post),
        _ => None,
    });
    posts.collect()
}

fn text_of(post: &ChatPost) -> &str {
    match &post.lines {
        RelayedLines::Card(card) => &card.sections[1],
        RelayedLines::PlayerCard { card, .. } => &card.sections[0],
        RelayedLines::Player { text, .. } => text,
    }
}

fn pinged(post: &ChatPost) -> Vec<u64> {
    post.pings.iter().map(|member| member.get()).collect()
}

fn said(core: &mut Core, text: &str, now: Instant) -> ChatPost {
    let mut posts = chat_posts(core.handle(line(&format!("Guild > Bob: {text}")), now));
    assert_eq!(posts.len(), 1, "{text}: {posts:?}");
    posts.remove(0)
}

#[test]
fn the_name_of_a_linked_member_after_an_at_sign_pings_the_member() {
    let cases: [(&str, &str, &[u64]); 9] = [
        ("@Steve are you there?", "<@7> are you there?", &[7]),
        ("hey @sTEVE, come", "hey <@7>, come", &[7]),
        ("(@steve)", "(<@7>)", &[7]),
        ("**@Steve**", "**<@7>**", &[7]),
        ("@some_player hi", "<@8> hi", &[8]),
        ("@Steve @Some_Player", "<@7> <@8>", &[7, 8]),
        ("@Steve @steve @STEVE", "<@7> <@7> <@7>", &[7]),
        // The bridge escapes what the player typed around the name, and not the mention.
        ("\\@Steve", "\\\\<@7>", &[7]),
        ("# <@Steve>", "\\# \\<<@7>>", &[7]),
    ];
    let (mut core, now) = pinging_core(settings());
    for (typed, shown, members) in cases {
        let post = said(&mut core, typed, now);
        assert_eq!(text_of(&post), shown, "{typed}");
        assert_eq!(pinged(&post), members, "{typed}");
    }
}

#[test]
fn other_text_after_an_at_sign_stays_as_typed_and_pings_nobody() {
    let cases = [
        ("@everyone", "@everyone"),
        ("@Everyone @HERE", "@Everyone @HERE"),
        ("@here", "@here"),
        ("<@&456> @Officer", "\\<@&456> @Officer"),
        ("<@7> <@!7>", "\\<@7> \\<@!7>"),
        // Outside the guild, without a link, and unknown.
        ("@Alex", "@Alex"),
        ("@Bob", "@Bob"),
        ("@Nobody", "@Nobody"),
        // No full name.
        ("@Ste", "@Ste"),
        ("@Steves", "@Steves"),
        ("@Steve_", "@Steve_"),
        ("@Steveé", "@Steveé"),
        ("@ Steve", "@ Steve"),
        ("Steve", "Steve"),
        // An address.
        ("mail me@steve.com", "mail me@steve.com"),
        ("https://example.com/@Steve", "https://example.com/@Steve"),
    ];
    let (mut core, now) = pinging_core(settings());
    for (typed, shown) in cases {
        let post = said(&mut core, typed, now);
        assert_eq!(text_of(&post), shown, "{typed}");
        assert_eq!(pinged(&post), [0; 0], "{typed}");
    }
}

// A mention would break the link, and code would show it raw.
#[test]
fn a_name_inside_a_link_or_inside_code_stays_as_typed_and_pings_nobody() {
    let cases = [
        "https://example.com/?u=@Steve",
        "https://example.com/a-@Steve/post",
        "HTTP://example.com/?u=@Steve",
        "(https://example.com/?u=@Steve)",
        "`@Steve`",
        "`hey @Steve, come`",
        "``a ` @Steve``",
        "``a @Steve`",
        "```@Steve``",
        "```@Steve```",
        "```a @Steve````",
        "`a` `@Steve`",
    ];
    let (mut core, now) = pinging_core(settings());
    for typed in cases {
        let post = said(&mut core, typed, now);
        assert_eq!(text_of(&post), typed, "{typed}");
        assert_eq!(pinged(&post), [0; 0], "{typed}");
        // The same name elsewhere in the line still pings, and nobody else does.
        let around = format!("@Steve {typed} @Some_Player");
        let post = said(&mut core, &around, now);
        assert_eq!(text_of(&post), format!("<@7> {typed} <@8>"), "{around}");
        assert_eq!(pinged(&post), [7, 8], "{around}");
    }
}

#[test]
fn a_name_after_a_link_or_a_backtick_that_starts_no_code_pings() {
    let cases = [
        ("https://example.com @Steve", "https://example.com <@7>"),
        ("https://example.com/<@Steve", "https://example.com/\\<<@7>"),
        ("https @Steve", "https <@7>"),
        ("`@Steve", "`<@7>"),
        ("`a` @Steve `", "`a` <@7> `"),
        ("`@Steve``", "`<@7>``"),
    ];
    let (mut core, now) = pinging_core(settings());
    for (typed, shown) in cases {
        let post = said(&mut core, typed, now);
        assert_eq!(text_of(&post), shown, "{typed}");
        assert_eq!(pinged(&post), [7], "{typed}");
    }
}

#[test]
fn officer_chat_pings_too() {
    let (mut core, now) = pinging_core(settings());
    let posts = chat_posts(core.handle(line("Officer > Bob: @Steve look"), now));
    assert_eq!(posts.len(), 1, "{posts:?}");
    assert_eq!(posts[0].channel, OFFICER_CHANNEL);
    assert_eq!(text_of(&posts[0]), "<@7> look");
    assert_eq!(pinged(&posts[0]), [7]);
}

#[test]
fn a_member_is_pinged_only_while_in_the_guild() {
    let (mut core, now) = pinging_core(settings());
    core.handle(line("Alex joined the guild!"), now);
    assert_eq!(pinged(&said(&mut core, "@Alex welcome", now)), [9]);
    core.handle(line("Alex left the guild!"), now);
    let post = said(&mut core, "@Alex bye", now);
    assert_eq!((text_of(&post), pinged(&post)), ("@Alex bye", vec![]));
}

// Nobody counts as a member before the first member list, also not a player whom the bridge
// knows from an earlier run.
#[test]
fn before_the_member_list_a_name_pings_nobody() {
    let (mut core, now) = ready_core_with((settings(), kept()));
    let post = said(&mut core, "@Steve", now);
    assert_eq!((text_of(&post), pinged(&post)), ("@Steve", vec![]));
}

#[test]
fn an_answer_of_the_bridge_pings_nobody() {
    let (mut core, now) = pinging_core(settings());
    let actions = core.handle(line("Guild > Bob: !pick @Steve, @Steve"), now);
    let posts = chat_posts(shown_over_time(&mut core, actions, now));
    let [asked, answered] = posts.as_slice() else {
        panic!("{posts:?}");
    };
    assert_eq!(pinged(asked), [7]);
    assert!(text_of(answered).contains("@Steve"), "{answered:?}");
    assert_eq!(pinged(answered), [0; 0]);
}

#[test]
fn each_chat_look_holds_the_mention_in_its_text() {
    let player = || settings().with_chat_look(ChatLook::AsPlayer);
    let cases = [
        ("card", settings()),
        ("as the player", player()),
        (
            "card as the player",
            player().with_player_post(PlayerPost::Card),
        ),
    ];
    for (look, settings) in cases {
        let (mut core, now) = pinging_core(settings);
        let post = said(&mut core, "@Steve hi @everyone", now);
        let shape = match &post.lines {
            RelayedLines::Card(_) => "card",
            RelayedLines::Player { .. } => "as the player",
            RelayedLines::PlayerCard { .. } => "card as the player",
        };
        assert_eq!(shape, look);
        assert_eq!(text_of(&post), "<@7> hi @everyone", "{look}");
        assert_eq!(pinged(&post), [7], "{look}");
    }
}

// Discord posted nothing for the refused webhook, so the card is the first post that pings.
#[test]
fn the_card_in_place_of_a_refused_webhook_post_pings() {
    let (mut core, now) = pinging_core(settings().with_chat_look(ChatLook::AsPlayer));
    let refused = core.handle(line("Guild > Bob: @Steve hi"), now);
    let instead = chat_posts(core.handle(Event::WebhookRefused(tag_of(&refused)), now));
    assert_eq!(instead.len(), 1, "{instead:?}");
    assert!(matches!(instead[0].lines, RelayedLines::Card(_)));
    assert_eq!(text_of(&instead[0]), "<@7> hi");
    assert_eq!(pinged(&instead[0]), [7]);
}

// Discord takes a mention out of a message when an edit does not allow it.
#[test]
fn the_edit_that_brings_the_head_keeps_the_mention() {
    let (mut core, now) = pinging_core(settings().with_card_head(HeadSize::Small));
    core.handle(heads_listed(&[]), now);
    let blank = Event::MarkUploaded {
        mark: Mark::Blank,
        emoji: NonZeroU64::new(950),
    };
    core.handle(blank, now);
    let actions = core.handle(line("Guild > Bob: @Steve hi"), now);
    let message = MessageRef {
        channel: GUILD_CHANNEL,
        message: MESSAGE_ID,
    };
    core.handle(posted(&actions, Some(message)), now);
    let post = chat_posts(actions).remove(0);
    assert_eq!((text_of(&post), pinged(&post)), ("<@7> hi", vec![7]));
    let edits = without_saves(core.handle(uploaded(BOB, Some(5001)), now));
    let [Action::EditMessage { card, pings, .. }] = edits.as_slice() else {
        panic!("{edits:?}");
    };
    let expected = [format!("{}**Bob**", head(BOB, 5001)), "<@7> hi".into()];
    assert_eq!(card.sections, expected);
    assert_eq!(*pings, [NonZeroU64::new(7).unwrap()]);
}

fn typed_text() -> impl Strategy<Value = String> {
    let pieces = [
        "@",
        "@Steve",
        "@some_player",
        "@everyone",
        "@here",
        "@Alex",
        "@Bob",
        "<@7>",
        "<@&8>",
        "<@",
        "<",
        ">",
        "\\",
        "[",
        "](",
        "#",
        "-#",
        "/",
        "_",
        "`",
        " ",
        "7",
        "é",
    ];
    prop::collection::vec(prop::sample::select(pieces.to_vec()), 1..10)
        .prop_map(|pieces| format!("x {} x", pieces.concat()))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        ..ProptestConfig::with_failure_persistence(
            FileFailurePersistence::WithSource("proptest-regressions"),
        )
    })]

    // Without the mentions of the members that the post names, no `<` is left without its escape,
    // so nothing that a player types becomes a mention of its own.
    #[test]
    fn only_the_named_members_are_mentioned_for_any_text(typed in typed_text()) {
        let (mut core, now) = pinging_core(settings());
        let post = said(&mut core, &typed, now);
        let mut left = text_of(&post).replace("\\\\", "").replace("\\<", "");
        for member in pinged(&post) {
            prop_assert!([7, 8].contains(&member), "{member} in {typed:?}");
            let mention = format!("<@{member}>");
            prop_assert!(left.contains(&mention), "no {mention} in {left:?}");
            left = left.replace(&mention, "");
        }
        prop_assert!(!left.contains('<'), "{left:?} is left of {typed:?}");
    }
}
