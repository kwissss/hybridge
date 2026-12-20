use super::offers::{DAY, core_with_offer, feed, info, queued};
use super::*;

#[test]
fn a_full_guild_makes_no_offer() {
    let (mut core, now) = connected_core_with(queued(&[8]));
    core.handle(Event::Tick, now);
    feed_online_list(&mut core, now);
    assert_eq!(feed(&mut core, info("Members: 125/125"), now), []);
    let (mut core, now) = core_with_offer();
    core.handle(
        line("[VIP] Alex left the guild!"),
        now + Duration::from_secs(2),
    );
    let actions = feed(
        &mut core,
        info("Members: 124/125"),
        now + Duration::from_secs(3),
    );
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Post { .. })),
        "the offer holds the only free slot: {actions:?}"
    );
}

#[test]
fn the_waitlist_reads_the_guild_info_when_a_slot_can_open() {
    let hour = Duration::from_secs(3600);
    let cases = [
        (
            "a leave",
            line("[VIP] Alex left the guild!"),
            Duration::ZERO,
            true,
        ),
        (
            "a kick",
            line("[VIP] Alex was kicked from the guild by [MVP+] KRISTIAAAAAAAAAN!"),
            Duration::ZERO,
            true,
        ),
        ("an hour of waiting", Event::Tick, hour, true),
        // The login asked for the guild info 3 seconds before now, and the event comes 3 seconds
        // after now.
        (
            "less than an hour",
            Event::Tick,
            hour - Duration::from_secs(7),
            false,
        ),
        (
            "a chat line",
            line("Guild > [VIP] Alex [Member]: hi"),
            Duration::ZERO,
            false,
        ),
    ];
    for (label, event, wait, read) in cases {
        let (mut core, now) = connected_core_with(queued(&[8]));
        core.handle(Event::Tick, now);
        feed_online_list(&mut core, now);
        feed(&mut core, info("Members: 125/125"), now);
        let permissions = now + Duration::from_secs(1);
        core.handle(Event::Tick, permissions);
        all_permissions(&mut core, permissions);
        let overview = now + Duration::from_secs(2);
        core.handle(Event::Tick, overview);
        core.handle(guild_info_packet(), overview);
        let sent = sends(core.handle(event, now + Duration::from_secs(3) + wait));
        assert_eq!(
            sent.contains(&Action::SendInGame("g info".into())),
            read,
            "{label}"
        );
    }
    let (mut core, now) = connected_core_with({
        let (settings, kept) = queued(&[8]);
        (settings.with_waitlist_channel(None), kept)
    });
    assert!(sends(core.handle(Event::Tick, now)).is_empty(), "closed");
    let channel = super::waitlist::SIGN_UP_CHANNEL.to_string();
    let control = format!("cfg:{}:set:joining.waitlist_channel", super::panel::PANEL);
    core.handle(
        super::panel::member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let actions = core.handle(
        super::panel::member_press(&control, &[&channel], &[ADMIN_ROLE], false, "b1"),
        now,
    );
    assert!(
        sends(actions).contains(&Action::SendInGame("g info".into())),
        "the waitlist turned on"
    );
}

#[test]
fn the_waitlist_reads_the_guild_info_when_it_turns_on_with_nobody_waiting() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = queued(&[]);
        (settings.with_waitlist_channel(None), kept)
    });
    core.handle(Event::Tick, now);
    let channel = super::waitlist::SIGN_UP_CHANNEL.to_string();
    let control = format!("cfg:{}:set:joining.waitlist_channel", super::panel::PANEL);
    core.handle(
        super::panel::member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let actions = core.handle(
        super::panel::member_press(&control, &[&channel], &[ADMIN_ROLE], false, "b1"),
        now,
    );
    assert_eq!(sends(actions), [Action::SendInGame("g info".into())]);
}

#[test]
fn an_invite_refused_for_its_permission_stops_the_offers_until_a_day_later() {
    let (mut core, now) = core_with_offer();
    // From Hypixel's rejections of a guild command, not captured.
    core.handle(
        line("You do not have permission to invite players!"),
        now + Duration::from_secs(2),
    );
    let reads =
        |actions: Vec<Action>| sends(actions).contains(&Action::SendInGame("g info".into()));
    let left = line("[VIP] Alex left the guild!");
    assert!(!reads(core.handle(left, now + Duration::from_secs(3))));
    assert!(reads(
        core.handle(Event::Tick, now + DAY + Duration::from_secs(2))
    ));
}
