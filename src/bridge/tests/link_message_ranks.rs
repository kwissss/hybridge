// What Check my progress on the link message does for a guild member.
use super::auto_rank_runs::{logged_in, logged_in_with};
use super::auto_ranks::{guild, profile, ranked_list, rule};
use super::coleweight_ranks::promotions;
use super::link_message::link_button;
use super::members_page::fetches;
use super::next_rank_promotions::{answered, check, failed, outcome};
use super::next_ranks::{asked, member_start, start};
use super::own_permissions::NO_PERMISSIONS;
use super::player_links::{link, press};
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
fn check_my_progress_shows_only_the_member_what_nextrank_shows() {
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
fn check_my_progress_promotes_and_the_entry_names_the_member() {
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
        entry_texts(&confirmed),
        ["📈\u{2002}**Member promoted**\n\
          **Player** · Alex\n\
          **Before** · Member\n\
          **After** · Elite\n\
          **By** · Automatic ranks, asked by <@7>\n\
          **Reason** · Elite asks for SkyBlock level 200."]
    );
}

#[test]
fn an_unlinked_member_always_gets_the_link_button() {
    let (on, _) = alex_asks(200);
    let off = on.clone().with_auto_ranks(false);
    let without_key = on.clone().with_lookups(false);
    for settings in [on, off, without_key] {
        let (mut core, now) = ready((settings, alex_asks(200).1));
        let hint = Card {
            sections: vec!["Link your Minecraft account first.".into()],
            buttons: vec![link_button()],
            undivided_buttons: true,
            ..answer("", "", YELLOW)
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
fn an_old_rank_button_shows_the_requirements_while_the_bridge_gives_no_ranks() {
    let (on, _) = alex_asks(200);
    let off = on.clone().with_auto_ranks(false);
    let without_key = on.with_lookups(false);
    for settings in [off, without_key] {
        let (mut core, now) = ready((settings, alex_asks(200).1));
        let none = untitled("This guild has no requirements.", GREEN);
        assert_eq!(core.handle(press(RANK, 7), now), privately(none).as_slice());
    }
}

#[test]
fn an_account_that_may_not_change_ranks_shows_the_requirements_without_a_promotion() {
    let (settings, kept) = alex_asks(200);
    let start = (settings.with_min_level(200), kept);
    let (mut core, now, _) = logged_in_with(start, &NO_PERMISSIONS, ranked_list());
    let checked = check(&mut core, press(RANK, 7), &alexs, now);
    assert_eq!(
        answered(&checked),
        "**Alex** meets the requirements.\n✅ SkyBlock level 200 (has **200**)"
    );
    assert_eq!(outcome(&mut core, checked, now), (None, vec![]));
}
