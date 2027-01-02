use super::join_requests::{JOINED, edits, request_posted, without_key};
use super::link_members::guild_list;
use super::offers::{dm_ref, ended, feed, info, offer};
use super::player_links::press;
use super::waitlist::{open_waitlist, refused, sign_up_ref, state};
use super::*;

const LASTS: Duration = Duration::from_secs(7200);

// Steve holds an offer. With an old name, the directory asks Mojang for him again.
fn holds_offer(queue: &[u64], old_name: bool) -> (Settings, Kept) {
    let (settings, mut kept) = open_waitlist();
    for name in &mut kept.player_names {
        if old_name && name.uuid == STEVE {
            name.at = unix_time(1_700_000_000 - 15 * 86_400);
        }
    }
    let waitlist = WaitlistState {
        offers: vec![offer(LASTS, Some(dm_ref()))],
        ..state(queue, Some(sign_up_ref()))
    };
    (settings, Kept { waitlist, ..kept })
}

fn listed(core: &mut Core, now: Instant) -> Vec<Action> {
    feed(core, guild_list(&["Steve"]), now)
}

fn mojang(status: u16) -> Event {
    let body = if status == 200 {
        super::player_links::MOJANG_STEVE
    } else {
        ""
    };
    fetched_with_limit(Fetch::UuidOfName("steve".into()), status, body, None)
}

fn steve_is_in_the_guild(core: &mut Core, now: Instant) {
    assert_eq!(
        core.handle(press("waitlist:join", 8), now),
        [refused("You are already in the guild.")]
    );
}

#[test]
fn an_offer_ends_when_the_member_list_shows_that_its_player_joined() {
    // Control: the guild notification of the same join ends the offer.
    let (mut core, now) = ready_core_with(holds_offer(&[], false));
    assert!(
        core.handle(line(JOINED), now)
            .contains(&ended("They joined the guild.", 2))
    );

    let (mut core, now) = ready_core_with(holds_offer(&[], false));
    let list = listed(&mut core, now);
    core.handle(Event::Tick, now + LASTS);
    // Control: the list put Steve in the guild.
    steve_is_in_the_guild(&mut core, now + LASTS);
    assert!(
        list.contains(&ended("They joined the guild.", 2)),
        "{list:#?}"
    );
}

#[test]
fn an_offer_ends_when_the_name_of_its_player_comes_after_the_join() {
    // Control: the offer ends when Mojang names the player at the join.
    let (mut core, now) = ready_core_with(holds_offer(&[], true));
    core.handle(line(JOINED), now);
    assert!(
        core.handle(mojang(200), now)
            .contains(&ended("They joined the guild.", 2))
    );

    let (mut core, now) = ready_core_with(holds_offer(&[], true));
    core.handle(line(JOINED), now);
    let mut late = core.handle(mojang(500), now);
    late.extend(listed(&mut core, now));
    late.extend(core.handle(mojang(200), now));
    core.handle(Event::Tick, now + LASTS);
    steve_is_in_the_guild(&mut core, now + LASTS);
    assert!(
        late.contains(&ended("They joined the guild.", 2)),
        "{late:#?}"
    );
}

#[test]
fn a_request_card_ends_when_the_member_list_shows_that_its_player_joined() {
    let says_joined = |actions: Vec<Action>| {
        edits(actions).iter().any(|edit| {
            matches!(edit, Action::EditMessage { card, .. }
                if card.sections[0].contains("**Steve** joined the guild."))
        })
    };
    // The bridge asked for the list again after the reconnect.
    let away = || {
        let (mut core, now) = connected_core_with(without_key());
        request_posted(&mut core, now);
        core.handle(Event::Disconnected(Side::Minecraft), now);
        let mut at = now + Duration::from_secs(20);
        core.handle(Event::Connected(Side::Minecraft), at);
        core.handle(account_login("TIDEWATERRRRRRRR"), at);
        let mut asked = false;
        for _ in 0..5 {
            at += Duration::from_secs(1);
            let sent = sends(core.handle(Event::Tick, at));
            asked |= sent.contains(&Action::SendInGame("g members".into()));
        }
        assert!(
            asked,
            "control: the list that comes is one that the bridge reads"
        );
        (core, at)
    };
    // Control: the card is still open after the reconnect.
    let (mut core, at) = away();
    assert!(says_joined(core.handle(line(JOINED), at)));

    let (mut core, at) = away();
    let list = listed(&mut core, at);
    assert!(says_joined(list), "the card stays open");
}

// The guild info came while Steve's offer still held the free slot.
#[test]
fn the_next_player_gets_the_slot_once_a_late_name_ends_the_offer() {
    let (mut core, now) = ready_core_with(holds_offer(&[9], true));
    listed(&mut core, now);
    let slots = || info("Members: 124/125");
    feed(&mut core, slots(), now);
    core.handle(mojang(200), now);
    let mut offered = None;
    for second in 1..=LASTS.as_secs() + 3700 {
        let at = now + Duration::from_secs(second);
        for sent in sends(core.handle(Event::Tick, at)) {
            if sent == Action::SendInGame("g mypermissions".into()) {
                all_permissions(&mut core, at);
            }
            if sent == Action::SendInGame("g info".into()) {
                let read = feed(&mut core, slots(), at);
                if format!("{read:?}").contains("**Slot offered**") {
                    offered = offered.or(Some(second));
                }
            }
        }
    }
    let offered = offered.expect("control: the next player gets the offer in the end");
    assert!(offered < 60, "only after {offered} seconds");
}

#[test]
fn a_join_that_only_the_member_list_shows_gets_no_welcome() {
    let welcomed = |event: fn() -> Vec<Event>| {
        let (settings, kept) = holds_offer(&[], false);
        let (mut core, now) = ready_core_with((settings.with_welcome(true), kept));
        let mut actions = feed(&mut core, event(), now);
        assert!(
            actions.contains(&ended("They joined the guild.", 2)),
            "{actions:#?}"
        );
        for second in 1..10 {
            actions.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
        }
        actions.contains(&Action::SendInGame(
            "gc Welcome to the guild, Steve!".into(),
        ))
    };
    assert!(welcomed(|| vec![line(JOINED)]));
    assert!(!welcomed(|| guild_list(&["Steve"])));
}

// The login read the free slots while Steve's offer still held the free one.
#[test]
fn the_next_player_gets_the_slot_once_the_member_list_ends_the_offer() {
    let (mut core, now) = ready_core_with(holds_offer(&[9], false));
    // How often the bridge read the free slots in the minute after `from`, and what followed.
    let minute = |core: &mut Core, from: u64| {
        let mut reads = 0;
        let mut followed = Vec::new();
        for second in from + 1..from + 60 {
            let at = now + Duration::from_secs(second);
            for sent in sends(core.handle(Event::Tick, at)) {
                if sent == Action::SendInGame("g mypermissions".into()) {
                    all_permissions(core, at);
                }
                if sent == Action::SendInGame("g info".into()) {
                    reads += 1;
                    followed.extend(feed(core, info("Members: 124/125"), at));
                }
            }
        }
        (reads, format!("{followed:?}").contains("**Slot offered**"))
    };
    feed(&mut core, guild_list(&[]), now);
    assert_eq!(minute(&mut core, 0), (1, false));
    // An open Members page reads the list again.
    let later = now + Duration::from_secs(60);
    let opened = super::members_page::officer_opens(&mut core, later);
    assert!(opened.contains(&Action::SendInGame("g members".into())));
    listed(&mut core, later);
    assert_eq!(minute(&mut core, 60), (1, true));
}
