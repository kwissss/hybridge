use super::bans::ban;
use super::coleweight::{asked, at_place, coleweight, coleweight_on, hidden};
use super::coleweight_joins::{linked_steve, posts, seconds};
use super::denied_requests::deny;
use super::expired_requests::EXPIRY;
use super::join_requests::{CARD, JOINED, REQUEST, edits, without_key};
use super::lookups::{answered, profiles};
use super::player_links::{directory_knows, link};
use super::waitlist::{open_waitlist, state};
use super::*;

const STEVES_ACCOUNT: NonZeroU64 = NonZeroU64::new(8).unwrap();
const LINKED: &str = "-# Linked to <@8>";
const READ: &str = "-# Linked to <@8> · Updated <t:1700000002:R>";
const FAILED: &str = "The Hypixel API is not available. Try again later.";
const NO_ANSWER: &str = "The Coleweight service didn't answer. Try again later.";

// The card of an action that posts or edits one.
fn card(actions: &[Action]) -> Card {
    let found = actions.iter().find_map(|action| match action {
        Action::Post {
            post: Post::Card { card, .. },
            ..
        }
        | Action::EditMessage { card, .. } => Some(card.clone()),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("no card: {actions:?}"))
}

// A player with both values, without a profile and with a hidden API, and with failed checks.
fn answers() -> [(Event, Event); 3] {
    [
        (
            fetched(profiles(STEVE), &auto_ranks::profile(STEVE, 31_200)),
            fetched(coleweight(STEVE), &at_place(6_560)),
        ),
        (
            fetched(profiles(STEVE), r#"{"success":true,"profiles":null}"#),
            fetched(coleweight(STEVE), &hidden()),
        ),
        (
            answered(profiles(STEVE), 500, ""),
            answered(coleweight(STEVE), 502, ""),
        ),
    ]
}

// The lines under the heading for the three answers. The bridge reads only what they need.
fn lines_with(min_level: u16, max_place: Option<u32>) -> [String; 3] {
    let level_shows = min_level > 0 || max_place.is_none();
    let place_shows = max_place.is_some() || min_level == 0;
    answers().map(|(level, place)| {
        let settings = coleweight_on()
            .with_min_level(min_level)
            .with_max_coleweight_place(max_place);
        let (mut core, now) = connected_core_with(linked_steve(settings));
        let mut actions = core.handle(line(REQUEST), now);
        let reads = actions.contains(&Action::Fetch(profiles(STEVE)));
        assert_eq!(reads, level_shows, "the level");
        assert_eq!(!asked(&actions).is_empty(), place_shows, "the Coleweight");
        actions.extend(core.handle(level, now));
        actions.extend(core.handle(place, now));
        let sections = card(&posts(actions)).sections;
        let [only] = sections.as_slice() else {
            panic!("{sections:?}");
        };
        let (heading, lines) = only.split_once('\n').unwrap();
        assert_eq!(heading, "### [VIP] Steve wants to join the guild");
        lines.to_string()
    })
}

#[test]
fn a_card_with_requirements_compares_the_player_with_each_one() {
    let level = [
        "✅ SkyBlock level 300 (has **312**)".to_string(),
        "❌ SkyBlock level 300 (no SkyBlock profile)".into(),
        format!("⚠️ SkyBlock level 300 (not checked). {FAILED}"),
    ];
    let place = [
        "❌ Top 5,000 in Coleweight (is **#6,560**)".to_string(),
        "⚠️ Top 5,000 in Coleweight (SkyBlock API is hidden)".into(),
        format!("⚠️ Top 5,000 in Coleweight (not checked). {NO_ANSWER}"),
    ];
    let small = [READ, READ, LINKED];
    let both = [0, 1, 2].map(|case| format!("{}\n{}\n{}", level[case], place[case], small[case]));
    assert_eq!(lines_with(300, Some(5_000)), both);
    let only_level = [0, 1, 2].map(|case| format!("{}\n{}", level[case], small[case]));
    assert_eq!(lines_with(300, None), only_level);
    // Without a read from Hypixel, there is no time.
    let only_place = [0, 1, 2].map(|case| format!("{}\n{LINKED}", place[case]));
    assert_eq!(lines_with(0, Some(5_000)), only_place);
}

#[test]
fn a_card_without_requirements_shows_the_values_as_facts() {
    assert_eq!(
        lines_with(0, None),
        [
            format!("**SkyBlock level** · 312\n**Coleweight** · 727.59 (#6,560)\n{READ}"),
            format!(
                "**SkyBlock level** · no SkyBlock profile\n\
                 **Coleweight** · SkyBlock API is hidden\n{READ}"
            ),
            format!(
                "**SkyBlock level** · not checked. {FAILED}\n\
                 **Coleweight** · not checked. {NO_ANSWER}\n{LINKED}"
            ),
        ]
    );
}

// The headings of the card when it is open, after a join, after a denial, and after the request
// expired, and the buttons of each.
#[test]
fn only_the_heading_has_the_hypixel_rank_in_each_state() {
    for ranked in ["[MVP++] Steve", "Steve"] {
        let request = REQUEST.replace("[VIP] Steve", ranked);
        let shown = |end: Option<(Event, u64)>| {
            let (mut core, now) = settled_core_with(without_key());
            let post = core.handle(line(&request), now);
            core.handle(posted(&post, Some(CARD)), now);
            let Some((event, after)) = end else {
                return card(&post);
            };
            card(&edits(core.handle(event, now + seconds(after))))
        };
        for (end, heading, buttons) in [
            (
                None,
                format!("### {ranked} wants to join the guild"),
                &["join-accept:Steve", "join-deny:Steve"][..],
            ),
            (
                Some((line(JOINED), 1)),
                format!("### {ranked} joined the guild"),
                &[],
            ),
            (
                Some((deny(CARD), 1)),
                format!("### {ranked}'s request was denied"),
                &[],
            ),
            (
                Some((Event::Tick, EXPIRY.as_secs())),
                format!("### The request from {ranked} expired"),
                &["join-invite:Steve"],
            ),
        ] {
            let card = shown(end);
            assert_eq!(card.sections[0].lines().next(), Some(heading.as_str()));
            assert_eq!(card.sections.len(), 1, "{heading}");
            let ids: Vec<&str> = card.buttons.iter().map(|button| &*button.id).collect();
            let site = ["https://sky.shiiyu.moe/stats/Steve"];
            assert_eq!(ids, [buttons, &site].concat(), "{heading}");
        }
    }
}

#[test]
fn a_request_with_a_rank_looks_up_only_the_name() {
    let (mut core, now) = connected_core();
    let request = line(&REQUEST.replace("[VIP]", "[MVP++]"));
    assert_eq!(
        core.handle(request, now),
        [Action::Fetch(Fetch::UuidOfName("steve".into()))]
    );
}

// Steve has the Discord account of OldSteve, who is banned, and member 9 waits for a slot.
fn other_account_banned(waitlist: WaitlistState) -> (Settings, Kept) {
    let (settings, kept) = open_waitlist();
    let old_steve = PlayerName {
        uuid: ALEX,
        name: "OldSteve".into(),
        at: wall(0),
    };
    let ban = Ban {
        uuid: ALEX,
        accounts: [STEVES_ACCOUNT].into(),
        ..ban("griefing", None)
    };
    let kept = Kept {
        links: vec![link(8, "Steve"), link(9, "Bob")],
        player_names: [directory_knows(&["Steve", "Bob"]), vec![old_steve]].concat(),
        bans: vec![ban],
        waitlist,
        ..kept
    };
    (settings.with_lookups(false), kept)
}

#[test]
fn everything_below_the_divider_stands_in_one_text() {
    let departure = |at, kick| Departure {
        uuid: STEVE,
        at: wall(at),
        kick,
    };
    let (settings, kept) = other_account_banned(state(&[9], None));
    let kept = Kept {
        departures: vec![
            departure(0, Some(Kick::Game { by: None })),
            departure(1, None),
        ],
        ..kept
    };
    let (mut core, now) = settled_core_with((settings, kept));
    let sections = card(&core.handle(line(REQUEST), now)).sections;
    assert_eq!(
        sections[1..],
        [
            "🚫 **OldSteve** is banned and used the same Discord account.\n\
          👢 Steve was kicked in the game on <t:1700000000:f>.\n\
          🚪 Steve left the guild on <t:1700000001:f>.\n\
          ⏳ Steve isn't on the waitlist, but 1 player is waiting."
        ]
    );
}

// A player with an offer passes nobody, so the card says nothing about the waitlist.
#[test]
fn the_card_of_a_player_with_an_offer_has_no_line_about_the_waitlist() {
    for holds_offer in [false, true] {
        let offers = Offer {
            member: STEVES_ACCOUNT,
            uuid: STEVE,
            left: Duration::from_secs(3600),
            dm: None,
        };
        let waitlist = WaitlistState {
            offers: if holds_offer { vec![offers] } else { vec![] },
            ..state(&[9], None)
        };
        let (mut core, now) = connected_core_with(other_account_banned(waitlist));
        let below = card(&posts(core.handle(line(REQUEST), now))).sections[1].clone();
        assert_eq!(below.contains("waitlist"), !holds_offer, "{below}");
    }
}

#[test]
fn a_failed_level_keeps_the_line_about_auto_accept_last() {
    let settings = settings().with_auto_accept(true).with_min_level(300);
    let (settings, kept) = linked_steve(settings);
    let kept = Kept {
        departures: vec![Departure {
            uuid: STEVE,
            at: wall(0),
            kick: None,
        }],
        ..kept
    };
    let (mut core, now) = settled_core_with((settings, kept));
    core.handle(line(REQUEST), now);
    let mut actions = core.handle(answered(profiles(STEVE), 500, ""), now);
    // The card asks again, and can show a player who meets the requirement.
    let level = fetched(profiles(STEVE), &auto_ranks::profile(STEVE, 31_200));
    actions.extend(core.handle(level, now));
    let sections = card(&posts(actions)).sections;
    assert!(
        sections[0].contains("✅ SkyBlock level 300 (has **312**)"),
        "{sections:?}"
    );
    assert_eq!(
        sections[1],
        "🚪 Steve left the guild on <t:1700000000:f>.\n\
         ⚠️ Hybridge didn't accept Steve automatically, because it couldn't check the SkyBlock level."
    );
}

// An admin sets a requirement while the card waits, so the card reads and shows its value.
#[test]
fn a_requirement_that_an_admin_sets_while_the_card_waits_gets_its_line() {
    let (settings, kept) = linked_steve(coleweight_on().with_min_level(300));
    let (mut core, now) = settled_core_with((settings, kept));
    let request = core.handle(line(REQUEST), now);
    assert_eq!(asked(&request), [], "control");
    let open = panel::member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    let set = panel::panel_press("text:joining.max_coleweight_place", &["5000"], "b7");
    assert_eq!(asked(&core.handle(set, now)), [coleweight(STEVE)]);
    let level = fetched(profiles(STEVE), &auto_ranks::profile(STEVE, 31_200));
    assert_eq!(posts(core.handle(level, now)), []);
    let place = fetched(coleweight(STEVE), &at_place(6_560));
    let shown = card(&core.handle(place, now)).sections;
    assert!(
        shown[0].contains("(has **312**)\n❌ Top 5,000 in Coleweight (is **#6,560**)"),
        "{shown:?}"
    );
}
