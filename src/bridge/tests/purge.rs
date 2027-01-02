use super::joining_page::private_text;
use super::members_page::{edited, feed, four_members, list_of, listed};
use super::panel::{linked_pages, member_press, panel_of, panel_press, text, values};
use super::setting_entries::audits;
use super::*;

pub(super) fn admin_opens(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(
        member_press("open:purge", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    )
}

pub(super) fn buttons(panel: &Panel) -> Vec<(&str, &str, Style)> {
    panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Buttons(buttons) => Some(buttons.iter().collect()),
            Block::Section { button, .. } => Some(vec![button]),
            _ => None,
        })
        .flatten()
        .map(|button| (button.label.as_str(), button.id.as_str(), button.style))
        .collect()
}

#[test]
fn officers_can_neither_open_the_purge_nor_press_its_buttons() {
    let (mut core, now) = ready_core();
    let opened = core.handle(
        member_press("open:purge", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    );
    assert_eq!(private_text(&opened), "Only admins can change settings.");
    admin_opens(&mut core, now);
    let pressed = core.handle(
        member_press("cfg:900:purge:review", &[], &[OFFICER_ROLE], false, "b1"),
        now,
    );
    assert_eq!(private_text(&pressed), "Only admins can change settings.");
    let mut topic = |roles: &[u64], token: &str| {
        let opened = core.handle(
            member_press("open:members_topic", &[], roles, false, token),
            now,
        );
        linked_pages(panel_of(&opened))
    };
    assert!(!topic(&[OFFICER_ROLE], "t2").contains(&"purge".into()));
    assert!(topic(&[ADMIN_ROLE], "t3").contains(&"purge".into()));
}

#[test]
fn with_a_key_admins_set_each_condition_in_a_form() {
    let (mut core, now) = ready_core();
    assert_eq!(
        values(panel_of(&admin_opens(&mut core, now)))[..3],
        [
            ("Last seen within", "Off"),
            ("Guild experience in 7 days", "Off"),
            ("New members safe for", "Off"),
        ]
    );
    let form = core.handle(panel_press("form:purge.min_experience", &[], "b1"), now);
    assert_eq!(
        form,
        [Action::PanelRespond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b1".into(),
            },
            response: PanelResponse::Form {
                id: "cfg:900:text:purge.min_experience".into(),
                title: "Guild experience condition".into(),
                fields: vec![FormField {
                    label: "Minimum guild experience in 7 days, or off".into(),
                    value: "off".into(),
                    long: false,
                    max_length: 10,
                    required: true,
                }],
            },
        }]
    );
    let refused = core.handle(panel_press("text:purge.last_seen_days", &["0"], "b2"), now);
    assert_eq!(
        private_text(&refused),
        "Write a whole number above 0, such as 30, or off."
    );
    let changes = [
        (
            "purge.last_seen_days",
            "30",
            "Last seen condition · Members › Purge\n**Before** · off\n**After** · 30 days",
        ),
        (
            "purge.min_experience",
            "50000",
            "Guild experience condition · Members › Purge\n**Before** · off\n**After** · 50,000",
        ),
        (
            "purge.new_member_days",
            "1",
            "New member protection · Members › Purge\n**Before** · off\n**After** · 1 day",
        ),
        (
            "purge.new_member_days",
            "OFF",
            "New member protection · Members › Purge\n**Before** · 1 day\n**After** · off",
        ),
    ];
    for (key, value, change) in changes {
        let actions = core.handle(panel_press(&format!("text:{key}"), &[value], "b3"), now);
        assert_eq!(audits(&actions), [change]);
    }
    let page = core.handle(panel_press("area:purge", &[], "b4"), now);
    assert_eq!(
        values(panel_of(&page))[..2],
        [
            ("Last seen within", "30 days"),
            ("Guild experience in 7 days", "50,000"),
        ]
    );
}

#[test]
fn without_a_key_only_the_last_seen_condition_is_offered() {
    let (mut core, now) = ready_core_with(settings().with_lookups(false));
    let opened = admin_opens(&mut core, now);
    let shown = text(panel_of(&opened));
    assert_eq!(
        values(panel_of(&opened)),
        [
            ("Last seen within", "Off"),
            ("Find members to purge", "Find")
        ]
    );
    assert!(
        shown.contains("-# The other stay conditions need a Hypixel key."),
        "{shown}"
    );
}

#[test]
fn admins_protect_a_rank_with_its_button() {
    let (mut core, now) = ready_core();
    let opened = admin_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let page = edited(&feed(&mut core, four_members(), later));
    assert!(page.contains("**Protected ranks**"), "{page}");
    let actions = core.handle(panel_press("purge:protect:Officer", &[], "b1"), later);
    assert_eq!(
        audits(&actions),
        ["Protected ranks · Members › Purge\n**Before** · none\n**After** · Officer"]
    );
    let panel = panel_of(&actions);
    let ranks: Vec<_> = buttons(panel)
        .into_iter()
        .filter(|(_, id, _)| id.contains(":protect:"))
        .collect();
    assert_eq!(
        ranks,
        [
            (
                "Guild Master",
                "cfg:900:purge:protect:Guild Master",
                Style::Secondary
            ),
            ("Officer", "cfg:900:purge:protect:Officer", Style::Success),
            ("Member", "cfg:900:purge:protect:Member", Style::Secondary),
        ]
    );
    assert!(
        !text(panel).contains("can't kick anyone yet"),
        "{}",
        text(panel)
    );
    let actions = core.handle(panel_press("purge:protect:Officer", &[], "b2"), later);
    assert_eq!(
        audits(&actions),
        ["Protected ranks · Members › Purge\n**Before** · Officer\n**After** · none"]
    );
}

// The bridge account holds the guild's lowest rank, so it can kick nobody yet.
#[test]
fn protection_is_set_for_every_rank_before_the_bridge_account_can_kick() {
    let (mut core, now) = ready_core();
    let opened = admin_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[MVP++] Notch ●  ", &[false]),
        line(""),
        line("                             -- Warden --"),
        listed("Alex ●  ", &[true]),
        line(""),
        line("                             -- New_Sprout --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
    ]);
    feed(&mut core, list, later);
    let page = core.handle(panel_press("area:purge", &[], "b1"), later);
    let panel = panel_of(&page);
    let ranks: Vec<_> = buttons(panel)
        .into_iter()
        .filter(|(_, id, _)| id.contains(":protect:"))
        .map(|(label, _, style)| (label, style))
        .collect();
    assert_eq!(
        ranks,
        [
            ("Guild Master", Style::Secondary),
            ("Warden", Style::Secondary),
            ("New_Sprout", Style::Secondary),
        ]
    );
    let shown = text(panel);
    assert!(
        shown.contains(
            "-# The bridge account's rank, New\\_Sprout, can't kick anyone yet. Protected ranks take effect once it has a higher rank."
        ),
        "{shown}"
    );
    let actions = core.handle(panel_press("purge:protect:Warden", &[], "b2"), later);
    assert_eq!(
        audits(&actions),
        ["Protected ranks · Members › Purge\n**Before** · none\n**After** · Warden"]
    );
}

pub(super) const LONG_AGO: u64 = 1_690_000_000;

pub(super) fn stay(last_seen_days: Option<u32>, min_experience: Option<u32>) -> Settings {
    settings()
        .with_last_seen_days(last_seen_days)
        .with_min_experience(min_experience)
}

// The page is open without a key, the member list came, and the read of the permissions and the
// guild info that it started came.
pub(super) fn listed_without_key(start: (Settings, Kept), list: Vec<Event>) -> (Core, Instant) {
    let (settings, kept) = start;
    let settings = settings.with_lookups(false);
    let (mut core, now) = ready_core_with((settings, kept));
    let opened = admin_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, list, later);
    all_permissions(&mut core, later);
    let settled = guild_info_answered(&mut core, later);
    (core, settled)
}

pub(super) fn review(core: &mut Core, now: Instant) -> String {
    text(panel_of(
        &core.handle(panel_press("purge:review", &[], "b1"), now),
    ))
}
