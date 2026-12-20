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
    assert_eq!(
        top(&open(&mut core, now)),
        "## Quiet Harbor Lanterns\n\
        -# Hybridge settings · Level 0 · 4/125 members · 2 online · since <t:1795898220:D>\n\
        ---\n\
        Connected to Hypixel as TIDEWATERRRRRRRR\n\
        Guild chat goes to <#42>\n\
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
