use super::auto_rank_runs::read_list;
use super::coleweight::asked;
use super::coleweight_ranks::{member_elite_officer, promotions};
use super::rank_graces::Read::*;
use super::rank_graces::{
    DAY, Guild, WEEK_LATER, answer, carl_at, carls_grace, demoting, ended, graces, list_with, none,
    written,
};
use super::restarts::Folder;
use super::*;
use crate::store::Store;

const DEMOTED: &str = "[MVP] Carl was demoted from Elite to Member";
const REFUSED: &str = "They already have that rank!";
const NOBODY: [&str; 0] = [];

fn demotion() -> PendingDemotion {
    PendingDemotion {
        uuid: CARL,
        from: "Elite".into(),
        to: "Member".into(),
        needed: 5_000,
        place: Some(5_431),
    }
}

// The rows that each save of the pending demotions writes and removes.
fn pending(actions: &[Action]) -> Vec<(Vec<PendingDemotion>, Vec<PlayerUuid>)> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Save(Part::PendingDemotions(changes)) => {
                Some((changes.written.clone(), changes.removed.clone()))
            }
            _ => None,
        })
        .collect()
}

pub(super) fn given(actions: &[Action]) -> Vec<(Vec<GivenRank>, Vec<PlayerUuid>)> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Save(Part::GivenRanks(changes)) => {
                Some((changes.written.clone(), changes.removed.clone()))
            }
            _ => None,
        })
        .collect()
}

pub(super) fn gives(uuid: PlayerUuid, rank: &str) -> (Vec<GivenRank>, Vec<PlayerUuid>) {
    let rank = rank.into();
    (vec![GivenRank { uuid, rank }], vec![])
}

// The entry of Carl's demotion, without its footer.
fn demotion_entry(actions: &[Action]) -> &str {
    let entries: Vec<&str> = (actions.iter())
        .filter_map(|action| match action {
            Action::Audit { card, .. } => card.sections[0].rsplit_once('\n'),
            _ => None,
        })
        .map(|(entry, _)| entry)
        .collect();
    let [entry] = entries[..] else {
        panic!("{actions:?}");
    };
    entry
}

fn starts_a_hold(actions: &[Action]) -> bool {
    (actions.iter()).any(|action| {
        matches!(action, Action::Save(Part::RankHolds(changes)) if !changes.written.is_empty())
    })
}

// The line of Carl's demotion went out, a week after the first run. With the actions of both runs.
fn carl_goes_down() -> (Guild, Vec<Action>, Vec<Action>) {
    let mut guild = Guild::new(member_elite_officer());
    let first = guild.run(0, &carl_at(Place(5_431)));
    let ran = guild.run(7, &carl_at(Place(5_431)));
    assert_eq!(promotions(&ran), ["Carl Member"]);
    (guild, first, ran)
}

// The promotions of the next run, in which Carl meets the place of Elite again. Steve is Elite
// then, because the member list of the tests names only the ranks that somebody holds.
fn carl_climbs_back(mut guild: Guild) -> Vec<String> {
    (guild.steve, guild.carl) = ("Elite", "Member");
    let ran = guild.run(8, &carl_at(Place(4_000)));
    promotions(&ran).into_iter().map(String::from).collect()
}

#[test]
fn a_demotion_is_saved_before_its_line_goes_out() {
    let (_, _, ran) = carl_goes_down();
    let at = |wanted: &dyn Fn(&Action) -> bool| ran.iter().position(wanted).unwrap();
    let saved = at(&|action| matches!(action, Action::Save(Part::PendingDemotions(_))));
    let sent = at(&|action| *action == Action::SendInGame("g setrank Carl Member".into()));
    assert!(saved < sent, "{ran:?}");
    assert_eq!(pending(&ran), [(vec![demotion()], vec![])]);
    // The stored rank waits for Hypixel.
    assert_eq!(given(&ran), []);
}

#[test]
fn the_line_of_an_automatic_demotion_settles_it_without_a_rank_hold() {
    let (mut guild, _, ran) = carl_goes_down();
    let confirmed = guild.line(DEMOTED);
    assert!(!starts_a_hold(&confirmed), "{confirmed:?}");
    // It counts against no officer's daily limit.
    let mut both = ran.iter().chain(&confirmed);
    assert!(!both.any(|action| matches!(action, Action::Save(Part::LimitUses(_)))));
    assert_eq!(given(&confirmed), [gives(CARL, "Member")]);
    assert_eq!(graces(&confirmed), ended(CARL));
    assert_eq!(pending(&confirmed), [(vec![], vec![CARL])]);
    assert_eq!(
        demotion_entry(&confirmed),
        "**Member demoted**\n\
          [MVP] Carl was demoted from Elite to Member\n\
          **Player:** Carl\n\
          **Reason:** From Elite to Member, because Elite asks for a coleweight place in the top 5,000, and theirs is 5,431."
    );
    assert_eq!(carl_climbs_back(guild), ["Carl Elite"]);
}

#[test]
fn a_demotion_by_hand_still_starts_a_rank_hold() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &carl_at(Place(5_431)));
    let lowered = guild.line(DEMOTED);
    assert!(starts_a_hold(&lowered), "{lowered:?}");
    assert_eq!(graces(&lowered), ended(CARL));
    assert_eq!(given(&lowered), [(vec![], vec![CARL])]);
}

#[test]
fn a_refused_demotion_is_dropped_and_the_next_run_tries_again() {
    let (mut guild, _, _) = carl_goes_down();
    let refused = guild.line(REFUSED);
    assert_eq!(pending(&refused), [(vec![], vec![CARL])]);
    assert_eq!(graces(&refused), none());
    assert_eq!(given(&refused), []);
    let ran = guild.run(8, &carl_at(Place(5_431)));
    assert_eq!(promotions(&ran), ["Carl Member"]);
}

// Hypixel can have made the change, so the member list tells.
#[test]
fn a_demotion_without_an_answer_waits_for_the_member_list() {
    for (carl, confirmed) in [("Member", true), ("Elite", false)] {
        let (mut guild, _, _) = carl_goes_down();
        let late = guild.now + Duration::from_secs(8);
        let unanswered = guild.core.handle(Event::Tick, late);
        assert_eq!(pending(&unanswered), []);
        let read = sends_over_time(&mut guild.core, unanswered, late);
        assert_eq!(read, [Action::SendInGame("g members".into())]);
        let after = late + Duration::from_secs(6);
        let listed = members_page::feed(&mut guild.core, list_with("Officer", carl), after);
        assert_eq!(pending(&listed), [(vec![], vec![CARL])]);
        assert!(!starts_a_hold(&listed), "{listed:?}");
        if confirmed {
            assert_eq!(given(&listed), [gives(CARL, "Member")]);
            assert_eq!(graces(&listed), ended(CARL));
        } else {
            assert_eq!((given(&listed), graces(&listed)), (vec![], none()));
        }
    }
}

// The kept state after a restart during Carl's demotion, as the store gives it back.
fn kept_through_a_restart(name: &str) -> (Settings, Kept) {
    let (_, first, ran) = carl_goes_down();
    let folder = Folder::new(name);
    let database = folder.0.join("hybridge.db");
    let store = Store::open(&database).unwrap();
    for action in first.iter().chain(&ran) {
        if let Action::Save(part) = action {
            store.save(part, wall(WEEK_LATER)).unwrap();
        }
    }
    drop(store);
    let stored = Store::open(&database).unwrap();
    let stored = stored.kept(wall(WEEK_LATER)).unwrap();
    let (settings, kept) = demoting(member_elite_officer());
    let kept = Kept {
        ranks_adopted: stored.ranks_adopted,
        given_ranks: stored.given_ranks,
        grace_periods: stored.grace_periods,
        pending_demotions: stored.pending_demotions,
        last_rank_run: stored.last_rank_run,
        ..kept
    };
    (settings.with_wall_start(wall(WEEK_LATER + 298)), kept)
}

// The bridge starts again 5 minutes after the run of day 7. The actions are those of its first
// member list.
fn restarted(carl: &'static str) -> (Guild, Vec<Action>) {
    let start = kept_through_a_restart(&format!("rank-graces-{carl}"));
    let mut guild = Guild::with(start, "Officer", carl);
    let listed = guild.started();
    guild.first -= Duration::from_secs(300) + DAY * 7;
    (guild, listed)
}

#[test]
fn a_demotion_that_hypixel_made_during_a_restart_settles_with_the_member_list() {
    let (guild, listed) = restarted("Member");
    assert!(!starts_a_hold(&listed), "{listed:?}");
    assert_eq!(given(&listed), [gives(CARL, "Member")]);
    assert_eq!(graces(&listed), ended(CARL));
    assert_eq!(pending(&listed), [(vec![], vec![CARL])]);
    assert_eq!(
        demotion_entry(&listed),
        "**Member demoted**\n\
          Carl was demoted from Elite to Member.\n\
          **Player:** Carl\n\
          **Reason:** From Elite to Member, because Elite asks for a coleweight place in the top 5,000, and theirs is 5,431."
    );
    assert_eq!(carl_climbs_back(guild), ["Carl Elite"]);
}

#[test]
fn a_demotion_that_a_restart_kept_from_hypixel_goes_out_with_the_next_run() {
    let (mut guild, listed) = restarted("Elite");
    assert_eq!(pending(&listed), [(vec![], vec![CARL])]);
    assert_eq!((given(&listed), graces(&listed)), (vec![], none()));
    let ran = guild.run(8, &carl_at(Place(5_431)));
    assert_eq!(promotions(&ran), ["Carl Member"]);
}

#[test]
fn the_line_of_a_demotion_after_a_restart_starts_no_rank_hold() {
    let start = kept_through_a_restart("rank-graces-line");
    let (mut core, now) = connected_core_with(start);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let confirmed = core.handle(line(DEMOTED), now);
    assert!(!starts_a_hold(&confirmed), "{confirmed:?}");
    assert_eq!(pending(&confirmed), [(vec![], vec![CARL])]);
}

#[test]
fn a_stop_keeps_the_demotion_that_waits_for_an_answer() {
    let (mut guild, _, _) = carl_goes_down();
    let stopped = guild
        .core
        .handle(Event::ShuttingDown(StopReason::Sigterm), guild.now);
    assert_eq!(pending(&stopped), []);
}

#[test]
fn a_rank_given_by_hand_is_exempt_until_the_member_meets_its_place() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &[]);
    let raised = guild.line("[MVP] Carl was promoted from Elite to Officer");
    assert_eq!(given(&raised), [(vec![], vec![CARL])]);
    guild.carl = "Officer";
    assert_eq!(graces(&guild.run(1, &carl_at(Place(5_431)))), none());
    let met = guild.run(2, &carl_at(Place(100)));
    assert_eq!(given(&met), [gives(CARL, "Officer")]);
    let lost = guild.run(3, &carl_at(Place(101)));
    let officer = GracePeriod {
        rank: "Officer".into(),
        place: 100,
        ..carls_grace(259_202 + 604_800, None)
    };
    assert_eq!(graces(&lost), written(officer));
}

#[test]
fn a_rank_that_a_run_gave_is_not_exempt() {
    let mut guild = Guild::new(member_elite_officer());
    let ran = guild.run(0, &[(BOB, Place(4_000))]);
    assert_eq!(promotions(&ran), ["Bob Elite"]);
    let promoted = guild.line("[VIP] Bob was promoted from Member to Elite");
    assert_eq!(given(&promoted), [gives(BOB, "Elite")]);
}

#[test]
fn a_promotion_by_hand_after_a_refused_one_is_exempt() {
    let mut guild = Guild::new(member_elite_officer());
    let ran = guild.run(0, &[(BOB, Place(4_000))]);
    assert_eq!(promotions(&ran), ["Bob Elite"]);
    guild.line(REFUSED);
    let promoted = guild.line("[VIP] Bob was promoted from Member to Elite");
    assert_eq!(given(&promoted), [(vec![], vec![BOB])]);
}

// The officer's line came before the bridge's went out, so the bridge takes its own back.
#[test]
fn a_change_by_hand_takes_back_a_demotion_that_still_waits() {
    let mut guild = Guild::new(member_elite_officer());
    let both = [(CARL, Hidden), (STEVE, Hidden)];
    guild.run(0, &both);
    let start = guild.first + DAY * 7;
    let started = guild.core.handle(Event::Tick, start);
    let list = list_with("Officer", "Elite");
    let (mut at, mut actions) = read_list(&mut guild.core, started, start, list);
    while promotions(&actions).is_empty() {
        actions = match asked(&actions)[..] {
            [Fetch::Coleweight(uuid)] => guild.core.handle(answer(uuid, &both), at),
            _ => {
                at += Duration::from_secs(1);
                guild.core.handle(Event::Tick, at)
            }
        };
    }
    assert_eq!(promotions(&actions), ["Carl Member"]);
    guild.now = at;
    let raised = guild.line("[VIP] Steve was demoted from Officer to Elite");
    assert!(starts_a_hold(&raised), "{raised:?}");
    assert_eq!(pending(&raised), [(vec![], vec![STEVE])]);
    assert_eq!(sends_over_time(&mut guild.core, raised, guild.now), []);
}

#[test]
fn a_leave_ends_the_period_and_a_return_brings_no_old_rank_back() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &carl_at(Place(5_431)));
    let left = guild.line("[MVP] Carl left the guild!");
    assert_eq!(graces(&left), ended(CARL));
    assert_eq!(given(&left), [(vec![], vec![CARL])]);
    guild.line("[MVP] Carl joined the guild!");
    let mojang = format!(r#"{{"id":"{CARL}","name":"Carl"}}"#);
    let found = fetched(Fetch::UuidOfName("carl".into()), &mojang);
    guild.core.handle(found, guild.now);
    // An officer gave Carl the old rank back in the game, and the bridge sees it in the list.
    let ran = guild.run(1, &carl_at(Place(5_431)));
    assert_eq!(graces(&ran), none());
}

#[test]
fn a_rank_change_and_a_leave_that_only_the_list_shows_end_the_period_too() {
    let gone = player_uuid("0123456789abcdef0123456789abcdef");
    let (settings, kept) = demoting(member_elite_officer());
    let grace = |uuid| GracePeriod {
        uuid,
        ..carls_grace(WEEK_LATER, None)
    };
    let rank = |uuid| GivenRank {
        uuid,
        rank: "Elite".into(),
    };
    let kept = Kept {
        ranks_adopted: true,
        given_ranks: vec![rank(CARL), rank(gone)],
        grace_periods: vec![grace(CARL), grace(gone)],
        last_rank_run: Some(wall(0)),
        ..kept
    };
    let mut guild = Guild::with((settings, kept), "Officer", "Member");
    let listed = guild.started();
    assert_eq!(graces(&listed), [(vec![], vec![gone, CARL])]);
    assert_eq!(given(&listed), [(vec![], vec![gone, CARL])]);
    assert_eq!(promotions(&listed), NOBODY);
}
