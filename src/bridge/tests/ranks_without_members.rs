// The rank menus of Rank roles and Command permissions offer the ranks that no member holds. The
// member list does not name such a rank, so opening one of the pages reads the guild data.
use super::account_leaves::LEFT;
use super::auto_rank_runs::logged_in_with;
use super::game_lines::GUILD_MASTER;
use super::kept_guild_ranks::guild_with_ranks;
use super::members_page::{BRIDGE_ACCOUNT, fetches};
use super::rank_graces::list_with;
use super::request_causes::{admin_opens, admin_presses};
use super::*;

const GUILD: Fetch = Fetch::Guild(BRIDGE_ACCOUNT);
// The answer about the key edited the panel, and its next edit can come this long after it.
const EDIT_GAP: Duration = Duration::from_secs(2);
const PAGES: [&str; 2] = ["rank_roles", "permissions"];

// The list names every rank but Elite, and an admin has the panel open.
fn panel_open(settings: Settings) -> (Core, Instant) {
    let list = list_with("Officer", "Member");
    let (mut core, now, _) = logged_in_with((settings, Kept::default()), &GUILD_MASTER, list);
    core.handle(admin_opens(7, "overview"), now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    (core, now)
}

// The admin goes to the page from the overview.
fn opens(core: &mut Core, page: &str, now: Instant) -> Vec<Action> {
    core.handle(admin_presses(7, "area:overview", &[]), now);
    core.handle(admin_presses(7, &format!("area:{page}"), &[]), now)
}

fn guild_reads(actions: &[Action]) -> usize {
    (fetches(actions).into_iter())
        .filter(|fetch| **fetch == GUILD)
        .count()
}

// The ranks that the redrawn page offers.
fn offered(actions: &[Action]) -> Vec<String> {
    let panel = (actions.iter())
        .find_map(|action| match action {
            Action::EditPanel { panel, .. } => Some(panel),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no redrawn page: {actions:?}"));
    (panel.blocks.iter())
        .flat_map(|block| match block {
            Block::Select(Select::Roles { placeholder, .. }) => (placeholder
                .strip_prefix("Role for "))
            .map(String::from)
            .into_iter()
            .collect(),
            Block::Select(Select::Choice { id, options, .. })
                if id.ends_with("permissions:rank") =>
            {
                options.iter().map(|(label, _)| label.clone()).collect()
            }
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn rank_roles_offers_a_rank_that_no_member_holds() {
    let (mut core, now) = panel_open(settings());
    let opened = opens(&mut core, "rank_roles", now);
    assert_eq!(guild_reads(&opened), 1);
    let answered = core.handle(guild_with_ranks(), now + EDIT_GAP);
    assert_eq!(
        offered(&answered),
        ["Guild Master", "Officer", "Elite", "Member"]
    );
}

#[test]
fn command_permissions_offers_a_rank_that_no_member_holds() {
    let (mut core, now) = panel_open(settings());
    let opened = opens(&mut core, "permissions", now);
    assert_eq!(guild_reads(&opened), 1);
    core.handle(admin_presses(7, "permissions:role", &["30"]), now);
    let answered = core.handle(guild_with_ranks(), now + EDIT_GAP);
    assert_eq!(
        offered(&answered),
        ["No rank ceiling", "Officer", "Elite", "Member"]
    );
}

#[test]
fn opening_a_page_again_reads_the_guild_after_an_hour_or_5_minutes_after_a_failure() {
    let failed = || fetched_with_limit(GUILD, 502, "", None);
    for page in PAGES {
        for (answer, pause) in [(guild_with_ranks(), 3_600), (failed(), 300)] {
            let (mut core, now) = panel_open(settings());
            assert_eq!(guild_reads(&opens(&mut core, page, now)), 1, "{page}");
            core.handle(answer, now);
            for (seconds, reads) in [(1, 0), (pause - 1, 0), (pause, 1)] {
                let again = opens(&mut core, page, now + Duration::from_secs(seconds));
                assert_eq!(guild_reads(&again), reads, "{page} after {seconds} seconds");
            }
        }
    }
}

#[test]
fn no_page_reads_the_guild_without_a_key_or_outside_a_guild() {
    for page in PAGES {
        let (mut core, now) = panel_open(settings());
        assert_eq!(guild_reads(&opens(&mut core, page, now)), 1, "{page}");
        let (mut core, now) = panel_open(settings().with_lookups(false));
        assert_eq!(guild_reads(&opens(&mut core, page, now)), 0, "{page}");
        let (mut core, now) = panel_open(settings());
        core.handle(line(LEFT), now);
        assert_eq!(guild_reads(&opens(&mut core, page, now)), 0, "{page}");
    }
}

#[test]
fn nicknames_and_role_sync_read_no_guild_data() {
    let (mut core, now) = panel_open(settings());
    for page in ["nicknames", "roles"] {
        assert_eq!(guild_reads(&opens(&mut core, page, now)), 0, "{page}");
    }
    assert_eq!(guild_reads(&opens(&mut core, "rank_roles", now)), 1);
}
