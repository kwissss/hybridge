// An underscore in a Minecraft name starts italics on Discord, so each name in Discord text shows
// escaped. A webhook's username and a menu option's label are plain text and stay as they are.
use super::panel::{input, panel_of, text};
use super::*;
use crate::bridge::bans::Ban;

fn banned(names: &[&str]) -> Kept {
    let uuid = |n: usize| player_uuid(&format!("{:032x}", n + 1));
    Kept {
        bans: (0..names.len())
            .map(|n| Ban {
                uuid: uuid(n),
                reason: "griefing".into(),
                officer: NonZeroU64::new(7).unwrap(),
                at: wall(0),
                until: None,
            })
            .collect(),
        player_names: names
            .iter()
            .enumerate()
            .map(|(n, name)| PlayerName {
                uuid: uuid(n),
                name: (*name).into(),
                at: wall(0),
            })
            .collect(),
        ..Kept::default()
    }
}

// The page shows 9 bans and names the rest below them.
#[test]
fn the_bans_page_escapes_the_names() {
    let mut names = vec!["_Steve_K_"; 9];
    names.push("_Alex_");
    let (mut core, now) = ready_core_with(banned(&names));
    let page = core.handle(input("open:bans", &[], &[OFFICER_ROLE], false, "t1"), now);
    let shown = text(panel_of(&page));
    assert!(
        shown.contains("**\\_Steve\\_K\\_** · no end\n-# griefing"),
        "{shown}"
    );
    assert!(
        shown.contains("-# Also banned: \\_Alex\\_. Use /unban to lift these."),
        "{shown}"
    );
}
