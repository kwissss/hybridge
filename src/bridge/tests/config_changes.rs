use super::auto_ranks::{members, opened_with, ranked_list};
use super::panel::{open, panel_of, panel_press, text};
use super::*;

// The text of the panel that closes when the open panel idles.
fn closed_after_idle(core: &mut Core, now: Instant) -> String {
    let actions = core.handle(Event::Tick, now + Duration::from_secs(600));
    let closed: Vec<&Panel> = actions
        .iter()
        .filter_map(|action| match action {
            Action::EditPanel { panel, .. } => Some(panel),
            _ => None,
        })
        .collect();
    let [panel] = closed.as_slice() else {
        panic!("{actions:?}");
    };
    text(panel)
}

fn last_change_line(core: &mut Core, now: Instant) -> Option<Block> {
    let overview = core.handle(panel_press("area:overview", &[], "c1"), now);
    panel_of(&overview).blocks.last().cloned()
}

fn recent_changes(core: &mut Core, now: Instant) -> String {
    let bridge = core.handle(panel_press("area:bridge_topic", &[], "c2"), now);
    let shown = text(panel_of(&bridge));
    match shown.split_once("-# **Recent changes**\n") {
        Some((_, changes)) => changes.into(),
        None => panic!("{shown}"),
    }
}

#[test]
fn a_rank_rules_change_shows_in_the_closed_panel_and_the_change_history() {
    let (mut core, now, _) = opened_with(
        (settings().with_version("0.1.4"), members(Vec::new())),
        ranked_list(),
    );
    core.handle(panel_press("auto_ranks:choose:Member", &[], "b1"), now);
    core.handle(panel_press("auto_ranks:choose:Elite", &[], "b2"), now);
    core.handle(
        panel_press(
            "auto_ranks:conditions:Elite",
            &["50000", "off", "off"],
            "b3",
        ),
        now,
    );
    core.handle(panel_press("auto_ranks:save", &[], "b4"), now);
    core.handle(panel_press("auto_ranks:confirm", &[], "b5"), now);
    assert_eq!(
        last_change_line(&mut core, now),
        Some(Block::Text(
            "-# Hybridge 0.1.4 · Last change by <@7> · <t:1700000010:R>".into()
        ))
    );
    assert_eq!(
        recent_changes(&mut core, now),
        "-# <@7> changed the rank rules · <t:1700000010:R>"
    );
    assert_eq!(
        closed_after_idle(&mut core, now),
        "### Settings panel closed\n1 setting changed:\n\
         - <@7> changed the rank rules: none → Member; Elite with 50,000 guild experience in 7 days"
    );
}

#[test]
fn a_command_permissions_change_shows_in_the_closed_panel_and_the_change_history() {
    let (mut core, now) = ready_core_with(settings().with_version("0.1.4"));
    open(&mut core, now);
    core.handle(panel_press("area:permissions", &[], "b1"), now);
    core.handle(panel_press("permissions:role", &["30"], "b2"), now);
    core.handle(panel_press("permissions:command:invite", &[], "b3"), now);
    core.handle(panel_press("permissions:rank", &["rank:Member"], "b4"), now);
    assert_eq!(
        last_change_line(&mut core, now),
        Some(Block::Text(
            "-# Hybridge 0.1.4 · Last change by <@7> · <t:1700000002:R>".into()
        ))
    );
    assert_eq!(
        recent_changes(&mut core, now),
        "-# <@7> changed the highest rank that <@&30> may give · <t:1700000002:R>\n\
         -# <@7> changed the commands for <@&30> · <t:1700000002:R>"
    );
    assert_eq!(
        closed_after_idle(&mut core, now),
        "### Settings panel closed\n2 settings changed:\n\
         - <@7> changed the commands for <@&30>: none → /invite\n\
         - <@7> changed the highest rank that <@&30> may give: none → Member"
    );
}
