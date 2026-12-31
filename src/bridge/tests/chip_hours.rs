use super::chips::{MEMBERS, chips_core, members_with, on, saves};
use super::fun::steve_types;
use super::members_page::feed;
use super::other_guild::{World, confirmed, moved};
use super::*;

// Three hours with a tick each minute, in which Steve writes nothing. Each read of the member list
// shows only this member online, or gets no answer. Gives the minutes of the reads, and Steve's
// chips at the end.
fn three_quiet_hours(settings: Settings, online: Option<&str>) -> (Vec<u64>, u64) {
    let (mut core, now) = chips_core(settings, &MEMBERS, vec![], &[]);
    let (mut reads, mut chips) = (Vec::new(), 500);
    for minute in 1..=180 {
        let at = now + Duration::from_secs(60 * minute);
        let actions = core.handle(Event::Tick, at);
        for row in saves(&actions).into_iter().flatten() {
            if row.uuid == STEVE {
                chips = row.balance;
            }
        }
        if actions.contains(&Action::SendInGame("g members".into())) {
            reads.push(minute);
            if let Some(online) = online {
                feed(&mut core, members_with(&MEMBERS, online), at);
            }
        }
    }
    (reads, chips)
}

#[test]
fn the_hourly_chips_need_a_member_list_each_hour() {
    let hourly = vec![60, 120, 180];
    // The bridge missed the logout of Steve when the list shows only Alex.
    for (online, chips) in [("Steve", 800), ("Alex", 600)] {
        let expected = (hourly.clone(), chips);
        assert_eq!(three_quiet_hours(on(), Some(online)), expected, "{online}");
    }
    let off = on().with_chips_per_hour(None);
    assert_eq!(three_quiet_hours(off, Some("Steve")), (vec![], 500));
    // Without an answer the pay stops 65 minutes after the last list.
    let (reads, chips) = three_quiet_hours(on(), None);
    assert!(reads.len() > 1, "{reads:?}");
    assert_eq!(chips, 606);
}

#[test]
fn a_chat_line_starts_the_hourly_chips_again_without_a_list() {
    let (mut core, now) = chips_core(on(), &MEMBERS, vec![], &[]);
    let at = |minute: u64| now + Duration::from_secs(60 * minute);
    let mut last = Vec::new();
    for minute in 1..=70 {
        last = saves(&core.handle(Event::Tick, at(minute)));
    }
    assert!(last.is_empty(), "{last:?}");
    let spoke = core.handle(steve_types("hi"), at(71));
    assert_eq!(saves(&spoke).len(), 1, "{spoke:?}");
}

// Carl of the other guild writes in guild chat. Gives how often the bridge read the member list in
// 90 minutes, and Carl's chips at the end.
#[test]
fn another_guild_brings_no_hourly_chips_and_no_reads_until_an_admin_confirms_it() {
    let mut world = World::with(on(), "other-guild-chips");
    moved(&mut world);
    let carl_writes = |world: &mut World| {
        let mut actions = world.line("Guild > Carl [Member]: hi");
        for _ in 0..90 {
            world.now += Duration::from_secs(60);
            actions.extend(world.handle(Event::Tick));
        }
        let list = Action::SendInGame("g members".into());
        let reads = actions.iter().filter(|action| **action == list).count();
        let mut paid = saves(&actions).into_iter().flatten();
        let chips = paid.rfind(|row| row.uuid == CARL);
        (reads, chips.map(|row| row.balance))
    };
    assert_eq!(carl_writes(&mut world), (0, None));
    confirmed(&mut world);
    let (reads, chips) = carl_writes(&mut world);
    assert!(reads > 0);
    assert_eq!(chips, Some(608));
}
