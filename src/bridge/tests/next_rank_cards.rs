use std::cell::Cell;

use super::auto_ranks::{guild, rule};
use super::coleweight_ranks::{placed, with_coleweight};
use super::lookups::{HYPIXEL_NO_PROFILES, profiles};
use super::members_page::BRIDGE_ACCOUNT;
use super::next_rank_promotions::{answered, check};
use super::next_ranks::{asked, member_start, start, without_join_dates};
use super::other_guild::{World, moved};
use super::purge::LONG_AGO;
use super::request_limits::throttled;
use super::*;

const GUILD: Fetch = Fetch::Guild(BRIDGE_ACCOUNT);

// The card about Alex, whose guild data is not read yet.
fn shown(elite: RankRule, answer: impl Fn(&Fetch) -> Event) -> String {
    let rules = without_join_dates(start(vec![member_start(), elite]));
    let (mut core, now, _) = auto_rank_runs::logged_in(rules);
    answered(&check(&mut core, asked("Alex"), &answer, now))
}

fn no_read(fetch: &Fetch) -> Event {
    panic!("a read: {fetch:?}")
}

#[test]
fn a_player_without_a_skyblock_profile_does_not_meet_the_level_of_a_rank() {
    let no_profile = |_: &Fetch| fetched(profiles(ALEX), HYPIXEL_NO_PROFILES);
    assert_eq!(
        shown(rule("Elite", None, None, Some(200)), no_profile),
        "**Alex**'s next rank is **Elite**.\n❌ SkyBlock level 200 (no SkyBlock profile)"
    );
}

#[test]
fn a_condition_that_the_guild_data_does_not_give_says_why() {
    let limited = "Hypixel limits the bridge right now. Try again in 4m.";
    let missing = "Hypixel's guild data doesn't have this player. Try again later.";
    let elite = || rule("Elite", Some(50_000), Some(1), None);
    let without_alex = guild().replace(ALEX.as_str(), BOB.as_str());
    for (answer, why) in [
        (throttled(GUILD, 240), limited),
        (fetched(GUILD, &without_alex), missing),
    ] {
        let answer = Cell::new(Some(answer));
        assert_eq!(
            shown(elite(), |_| answer.take().expect("one read")),
            format!(
                "**Alex**'s next rank is **Elite**.\n\
                 ⚠️ 1 day in the guild (not checked). {why}\n\
                 ⚠️ 50,000 guild experience in 7 days (not checked). {why}"
            )
        );
    }
}

#[test]
fn a_hidden_api_and_an_unread_level_each_keep_their_own_reason() {
    let elite = RankRule {
        level: Some(200),
        ..placed("Elite", 500)
    };
    let (mut core, now, _) =
        auto_rank_runs::logged_in(with_coleweight(start(vec![member_start(), elite])));
    let answer = |fetch: &Fetch| match fetch {
        Fetch::Profiles(_) => next_rank_promotions::failed(fetch),
        _ => fetched(fetch.clone(), &coleweight::hidden()),
    };
    assert_eq!(
        answered(&check(&mut core, asked("Alex"), &answer, now)),
        "**Alex**'s next rank is **Elite**.\n\
         ⚠️ SkyBlock level 200 (not checked). The Hypixel API is not available. Try again later.\n\
         ⚠️ Top 500 in Coleweight (SkyBlock API is hidden)"
    );
}

#[test]
fn a_name_with_underscores_is_bold_on_the_card() {
    let start = || {
        let (settings, kept) = start(vec![member_start(), rule("Elite", None, Some(300), None)]);
        let names = seen_members(&[(ALEX, "_Alex_", LONG_AGO)]).player_names;
        let kept = Kept {
            player_names: names,
            ..kept
        };
        let list = members_page::list_of(vec![
            line("                             -- Guild Master --"),
            members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
            line("                             -- Elite --"),
            members_page::listed("[VIP] Steve ●  ", &[false]),
            line("                             -- Member --"),
            members_page::listed("[MVP+] _Alex_ ●  ", &[false]),
        ]);
        auto_rank_runs::logged_in_with((settings, kept), &GUILD_MASTER, list)
    };
    let (mut core, now, _) = start();
    assert_eq!(
        answered(&check(&mut core, asked("_Alex_"), &no_read, now)),
        "**\\_Alex\\_**'s next rank is **Elite**.\n❌ 300 days in the guild (has **231**)"
    );
    let (mut core, now, _) = start();
    core.handle(line("[MVP+] _Alex_ left the guild!"), now);
    let mojang = |fetch: &Fetch| {
        let body = format!(r#"{{"id":"{ALEX}","name":"_Alex_"}}"#);
        fetched(fetch.clone(), &body)
    };
    assert_eq!(
        answered(&check(&mut core, asked("_Alex_"), &mojang, now)),
        "❌\u{2002}**\\_Alex\\_** isn't in the guild."
    );
}

#[test]
fn while_the_bridge_checks_its_guild_the_card_says_that_the_experience_waits_for_it() {
    let officer = rule("Officer", Some(50_000), None, None);
    let rules = Part::RankRules(vec![member_start(), officer]);
    let on = settings().with_auto_ranks(true);
    let mut world = World::keeping(on, vec![rules], "other-guild-next-rank");
    moved(&mut world);
    assert_eq!(
        answered(&world.handle(asked("Alex"))),
        "**Alex**'s next rank is **Officer**.\n\
         ⚠️ 50,000 guild experience in 7 days (not checked). Hybridge is checking which guild \
         the bridge account is in. Try again in a minute."
    );
}

// The pause after the failed read sends no second one.
#[test]
fn a_second_question_still_says_that_hypixel_refuses_the_key() {
    let elite = rule("Elite", Some(50_000), None, None);
    let (mut core, now, _) = auto_rank_runs::logged_in(start(vec![member_start(), elite]));
    let refused = |fetch: &Fetch| {
        let body = r#"{"success":false,"cause":"Invalid API key"}"#;
        fetched_with_limit(fetch.clone(), 403, body, None)
    };
    let text = "**Alex**'s next rank is **Elite**.\n\
                ⚠️ 50,000 guild experience in 7 days (not checked). Hypixel refuses the bridge's \
                API key. The person who hosts the bridge can replace it.";
    let first = check(&mut core, asked("Alex"), &refused, now);
    assert_eq!(answered(&first), text);
    let later = now + Duration::from_secs(60);
    let second = check(&mut core, asked("Alex"), &no_read, later);
    assert_eq!(answered(&second), text);
}
