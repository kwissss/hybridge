use super::panel::{member_press, open, panel_of, panel_press, text};
use super::setup::top;
use super::*;

fn without_channels() -> (Settings, Kept) {
    (
        settings().with_log_channel(None).with_officer_channel(None),
        ranked_kept(),
    )
}

#[test]
fn the_recommended_list_stays_after_the_setup_with_a_button_for_each_open_item() {
    let (mut core, now) = ranked_core_with(without_channels());
    core.handle(
        super::feature_permissions::channels(&[(GUILD_CHANNEL.get(), true)]),
        now,
    );
    assert_eq!(
        top(&open(&mut core, now)),
        "## Quiet Harbor Lanterns\n\
        -# Hybridge settings · Level 0 · 4/125 members · 2 online · since <t:1795898220:D>\n\
        ---\n\
        -# 🟢 Connected to Hypixel as TIDEWATERRRRRRRR\n\
        -# 🟢 Guild chat goes to <#42>\n\
        ---\n\
        -# Recommended · 3 of 5 done\n\
        ⬜ Log channel\n\
        ⬜ Officer channel\n\
        ✅ Officer roles\n\
        ✅ Admin roles\n\
        ✅ Hypixel API key\n\
        [Log channel][Officer channel]\n\
        ---"
    );
}

#[test]
fn a_recommended_button_opens_the_page_of_its_item_and_is_kept_as_pressed() {
    let (mut core, now) = ranked_core_with(without_channels());
    open(&mut core, now);
    let actions = core.handle(panel_press("recommended:log_channel", &[], "b1"), now);
    assert!(
        text(panel_of(&actions)).starts_with("## Channels\n"),
        "{actions:?}"
    );
    assert!(
        actions.contains(&Action::Save(Part::RecommendedPressed(vec![
            Recommended::LogChannel
        ]))),
        "{actions:?}"
    );
    let back = core.handle(panel_press("area:overview", &[], "b2"), now);
    let shown = top(panel_of(&back));
    assert!(
        shown.contains(
            "-# Recommended · 3 of 5 done\n\
            ⬜ Log channel\n\
            ⬜ Officer channel\n\
            ✅ Officer roles\n\
            ✅ Admin roles\n\
            ✅ Hypixel API key\n\
            [Officer channel]\n"
        ),
        "{shown}"
    );
}

#[test]
fn the_api_key_button_opens_the_bridge_page() {
    let (mut core, now) = ranked_core_with((settings().with_lookups(false), ranked_kept()));
    open(&mut core, now);
    let actions = core.handle(panel_press("recommended:api_key", &[], "b1"), now);
    assert!(
        text(panel_of(&actions)).starts_with("## 🌉\u{2002}Bridge\n"),
        "{actions:?}"
    );
}

#[test]
fn the_recommended_list_goes_away_once_each_item_is_set_or_pressed() {
    let kept = Kept {
        recommended_pressed: vec![Recommended::OfficerChannel, Recommended::LogChannel],
        ..ranked_kept()
    };
    let (settings, _) = without_channels();
    let (mut core, now) = ranked_core_with((settings, kept));
    let shown = top(&open(&mut core, now));
    assert!(!shown.contains("Recommended"), "{shown}");
}

// Its buttons open admin pages.
#[test]
fn an_officer_sees_no_recommended_list() {
    let (mut core, now) = ranked_core_with(without_channels());
    let opened = core.handle(
        member_press("open:overview", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    );
    let shown = top(panel_of(&opened));
    assert!(!shown.contains("Recommended"), "{shown}");
}

fn pressed_saves(actions: &[Action]) -> Vec<&Vec<Recommended>> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Save(Part::RecommendedPressed(items)) => Some(items),
            _ => None,
        })
        .collect()
}

// The reset takes the log and officer channels back to none, so their buttons show again.
#[test]
fn a_reset_of_the_channels_brings_back_their_recommended_buttons() {
    let kept = Kept {
        recommended_pressed: vec![
            Recommended::LogChannel,
            Recommended::OfficerChannel,
            Recommended::ApiKey,
        ],
        ..ranked_kept()
    };
    let (mut core, now) = ranked_core_with((settings().with_lookups(false), kept));
    open(&mut core, now);
    core.handle(panel_press("area:channels", &[], "b1"), now);
    core.handle(panel_press("reset:channels", &[], "b2"), now);
    let reset = core.handle(panel_press("confirm_reset:channels", &[], "b3"), now);
    assert_eq!(
        pressed_saves(&reset),
        [&vec![Recommended::ApiKey]],
        "{reset:?}"
    );
    let back = core.handle(panel_press("area:overview", &[], "b4"), now);
    let shown = top(panel_of(&back));
    assert!(
        shown.contains("[Log channel][Officer channel]\n"),
        "{shown}"
    );
}

// The channels and roles of the old server mean nothing on the next one. The API key stays.
#[test]
fn a_move_to_another_server_brings_back_the_recommended_buttons_of_its_channels_and_roles() {
    let kept = Kept {
        recommended_pressed: vec![Recommended::OfficerRoles, Recommended::ApiKey],
        bridge_server: Some(SERVER),
        ..ranked_kept()
    };
    let (mut core, now) = ranked_core_with(kept);
    open(&mut core, now);
    core.handle(panel_press("move:server", &[], "b1"), now);
    let moved = core.handle(panel_press("confirm_move:server", &[], "b2"), now);
    assert_eq!(
        pressed_saves(&moved),
        [&vec![Recommended::ApiKey]],
        "{moved:?}"
    );
}
