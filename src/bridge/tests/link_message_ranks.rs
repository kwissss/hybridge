// What Check my rank on the link message does.
use super::auto_rank_runs::{logged_in, logged_in_with};
use super::auto_ranks::{guild, profile, ranked_list, rule};
use super::coleweight_ranks::promotions;
use super::members_page::fetches;
use super::next_rank_promotions::{answered, check, failed, outcome};
use super::next_ranks::{asked, member_start, start};
use super::own_permissions::NO_PERMISSIONS;
use super::player_links::{link, press};
use super::setting_entries::audits;
use super::*;

const RANK: &str = "link-message:rank";

// Member 7 is Alex, who has level 200, and 231 days in the guild.
fn alex_asks(level: u32) -> (Settings, Kept) {
    let (settings, kept) = start(vec![member_start(), rule("Elite", None, None, Some(level))]);
    let links = vec![link(7, "Alex")];
    (settings, Kept { links, ..kept })
}

fn ready(start: (Settings, Kept)) -> (Core, Instant) {
    let (core, now, _) = logged_in(start);
    (core, now)
}

fn alexs(fetch: &Fetch) -> Event {
    let body = match fetch {
        Fetch::Profiles(uuid) => profile(*uuid, 20_000),
        _ => guild(),
    };
    fetched(fetch.clone(), &body)
}

fn privately(card: Card) -> [Action; 1] {
    [Action::Respond {
        interaction: interaction("b1"),
        response: Response::PrivateCard(card),
    }]
}

#[test]
fn check_my_rank_shows_only_the_member_what_nextrank_shows() {
    let text = "**Alex**'s next rank is **Elite**.\n❌ SkyBlock level 201 (has **200**)";
    let (mut core, now) = ready(alex_asks(201));
    let checked = check(&mut core, press(RANK, 7), &alexs, now);
    let first = Action::Respond {
        interaction: interaction("b1"),
        response: Response::Deferred { ephemeral: true },
    };
    assert_eq!(checked.first(), Some(&first));
    assert_eq!(answered(&checked), text);
    let (mut core, now) = ready(alex_asks(201));
    let typed = check(&mut core, asked(""), &alexs, now);
    assert_eq!(answered(&typed), text, "control: /nextrank");
}

#[test]
fn check_my_rank_promotes_and_the_entry_names_the_member() {
    let (mut core, now) = ready(alex_asks(200));
    let checked = check(&mut core, press(RANK, 7), &alexs, now);
    assert!(
        answered(&checked).ends_with("They get Elite now."),
        "{checked:?}"
    );
    let sent = sends_over_time(&mut core, checked, now);
    assert_eq!(promotions(&sent), ["Alex Elite"]);
    let promoted = "[MVP+] Alex was promoted from Member to Elite";
    let confirmed = core.handle(line(promoted), now + Duration::from_secs(5));
    assert_eq!(
        audits(&confirmed),
        [format!(
            "{promoted}\n\
             **Player:** Alex\n\
             **By:** <@7>\n\
             **Reason:** From Member to Elite, whose rule asks for SkyBlock level 200."
        )]
    );
}

#[test]
fn an_unlinked_member_always_gets_the_link_hint() {
    let (on, _) = alex_asks(200);
    let off = on.clone().with_auto_ranks(false);
    let without_key = on.clone().with_lookups(false);
    let way = " Not in the guild? Run /link with your Minecraft name. It checks your Hypixel profile for your Discord name.";
    for (settings, way) in [(on, way), (off, way), (without_key, "")] {
        let (mut core, now) = ready((settings, alex_asks(200).1));
        let text = format!("To link, run /link here, then type `!link <code>` in guild chat.{way}");
        let hint = Card {
            buttons: vec![Button {
                id: "link-code".into(),
                label: "Get a link code",
                kind: ButtonKind::Grey,
                emoji: None,
                disabled: false,
            }],
            ..answer("Link", &text, YELLOW)
        };
        for _ in 0..2 {
            assert_eq!(
                core.handle(press(RANK, 8), now),
                privately(hint.clone()).as_slice()
            );
        }
    }
}

#[test]
fn a_second_press_at_once_after_a_failed_read_sends_no_request() {
    let wait = answer(
        "Next rank",
        "Wait a few seconds before you use /nextrank again.",
        RED,
    );
    let (mut core, now) = ready(alex_asks(200));
    let checked = check(&mut core, press(RANK, 7), &failed, now);
    assert_eq!(fetches(&checked), [&Fetch::Profiles(ALEX)]);
    assert_eq!(
        core.handle(press(RANK, 7), now),
        privately(wait.clone()).as_slice()
    );
    // The command shares the wait.
    let typed = core.handle(asked(""), now);
    assert_eq!(fetches(&typed), Vec::<&Fetch>::new());
    // Then the pause of the lookups holds the request back.
    let later = now + Duration::from_secs(3);
    let again = check(&mut core, press(RANK, 7), &failed, later);
    assert_eq!(fetches(&again), Vec::<&Fetch>::new());
    assert_eq!(
        answered(&again),
        "**Alex**'s next rank is **Elite**.\n⚠️ SkyBlock level 200 (not checked). The Hypixel API is not available. Try again later."
    );
    let after = now + Duration::from_secs(60);
    let again = core.handle(press(RANK, 7), after);
    assert_eq!(fetches(&again), [&Fetch::Profiles(ALEX)]);
}

#[test]
fn an_old_rank_button_says_why_the_bridge_gives_no_ranks() {
    let (on, _) = alex_asks(200);
    let off = on.clone().with_auto_ranks(false);
    let without_key = on.with_lookups(false);
    for (settings, text, color) in [
        (off, "Officers give the ranks in this guild.", GREEN),
        (
            without_key,
            "❌ Automatic ranks need a Hypixel key. The person who hosts the bridge can set one.",
            RED,
        ),
    ] {
        let (mut core, now) = ready((settings, alex_asks(200).1));
        assert_eq!(
            core.handle(press(RANK, 7), now),
            privately(untitled(text, color)).as_slice()
        );
    }
}

#[test]
fn an_account_that_may_not_change_ranks_answers_without_a_promotion() {
    let (mut core, now, _) = logged_in_with(alex_asks(200), &NO_PERMISSIONS, ranked_list());
    let checked = check(&mut core, press(RANK, 7), &alexs, now);
    assert_eq!(
        answered(&checked),
        "**Alex**'s next rank is **Elite**.\n✅ SkyBlock level 200 (has **200**)"
    );
    assert_eq!(outcome(&mut core, checked, now), (None, vec![]));
}
