use super::auto_rank_runs::{logged_in, on, read, read_list};
use super::auto_ranks::{list_with_dave, rule};
use super::coleweight::asked;
use super::coleweight_ranks::{answer_reads, member_elite_officer, with_coleweight};
use super::daily_run_requests::run_times;
use super::joining_page::private_text;
use super::panel::{member_press, panel_of, panel_press, text};
use super::purge::buttons;
use super::rank_graces::Read::*;
use super::rank_graces::{Read, answer, carl_at, carls_grace, graces};
use super::setting_entries::audits;
use super::*;

const SWITCH: &str = "toggle:auto_ranks.demote_lost_place";
const BOTH: [(PlayerUuid, Read); 2] = [(CARL, Place(5_431)), (STEVE, Hidden)];

// The page is open, automatic ranks are on, and their last run was an hour before the start.
fn page((settings, kept): (Settings, Kept)) -> (Core, Instant) {
    let kept = Kept {
        last_rank_run: Some(wall(2) - Duration::from_secs(3_600)),
        ..kept
    };
    let (mut core, now, _) = logged_in((settings, kept));
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    let opened = core.handle(open, now);
    let (later, _) = read(&mut core, opened, now);
    (core, later)
}

fn with_places() -> (Core, Instant) {
    page(with_coleweight(on(member_elite_officer())))
}

// The panel fills in with each read, and this is its last text.
fn edited(actions: &[Action]) -> String {
    let mut edits = actions.iter().filter_map(|action| match action {
        Action::EditPanel { panel, .. } => Some(text(panel)),
        _ => None,
    });
    edits.next_back().expect("an edit of the panel")
}

fn preview_of(panel: &str) -> &str {
    let at = panel.find("### Preview").expect("a preview");
    &panel[at..]
}

// Whether the panel shows Confirm.
fn confirms(actions: &[Action]) -> bool {
    buttons(panel_of(actions))
        .iter()
        .any(|(label, _, _)| *label == "Confirm")
}

#[test]
fn turning_the_switch_on_shows_the_members_at_risk_and_confirm_gives_them_a_week() {
    let (mut core, now) = with_places();
    let pressed = core.handle(panel_press(SWITCH, &[], "b1"), now);
    assert_eq!(audits(&pressed), Vec::<String>::new());
    let shown = text(panel_of(&pressed));
    assert_eq!(
        preview_of(&shown),
        "### Preview\n\
         **Nobody is below the Coleweight place of their rank.**\n\
         -# Coleweight places read for 0 of 4. The list fills in as they come."
    );
    assert!(!confirms(&pressed));
    let early = core.handle(panel_press("auto_ranks:confirm", &[], "b2"), now);
    assert_eq!(
        private_text(&early),
        "The preview isn't done yet. Confirm once it shows every member."
    );
    let (at, reads, all) = answer_reads(&mut core, pressed, now, |uuid| answer(uuid, &BOTH));
    assert_eq!(reads.len(), 4);
    assert_eq!(graces(&all), []);
    let shown = edited(&all);
    assert_eq!(
        preview_of(&shown),
        "### Preview\n\
         **2 members are below the Coleweight place of their rank.** They get 7 days to meet it \
         again. Check the list, then confirm.\n\
         Carl · Elite · Coleweight place 5,431, needs the top 5,000\n\
         Steve · Officer · SkyBlock API hidden, needs the top 100"
    );
    let confirmed = core.handle(panel_press("auto_ranks:confirm", &[], "b3"), at);
    assert_eq!(
        audits(&confirmed),
        [
            "Demotions for a lost place · Members › Automatic ranks\n**Before** · off\n**After** · on"
        ]
    );
    assert!(confirmed.contains(&Action::Save(Part::RanksAdopted(true))));
    // The run starts at once, and the places of the preview still count.
    assert_eq!(run_times(&confirmed), [None]);
    let (later, listed) = read(&mut core, confirmed, at);
    let (_, reads, ran) = answer_reads(&mut core, listed, later, |uuid| answer(uuid, &BOTH));
    assert_eq!(reads, []);
    let [Some(started)] = run_times(&ran)[..] else {
        panic!("{ran:?}");
    };
    let [(rows, removed)] = &graces(&ran)[..] else {
        panic!("{ran:?}");
    };
    assert!(removed.is_empty());
    let carl = GracePeriod {
        until: started + Duration::from_secs(604_800),
        ..carls_grace(0, None)
    };
    assert_eq!(rows[0], carl);
    assert_eq!((rows[1].uuid, rows[1].until), (STEVE, carl.until));
}

#[test]
fn cancel_leaves_the_switch_off() {
    let (mut core, now) = with_places();
    core.handle(panel_press(SWITCH, &[], "b1"), now);
    let cancelled = core.handle(panel_press("auto_ranks:cancel", &[], "b2"), now);
    assert_eq!(audits(&cancelled), Vec::<String>::new());
    let shown = text(panel_of(&cancelled));
    assert!(shown.contains("### Ladder"), "{shown}");
    let switch = buttons(panel_of(&cancelled))[1];
    assert_eq!(switch.0, "Off");
}

#[test]
fn the_preview_counts_the_failed_reads_and_confirm_still_appears() {
    let (mut core, now) = with_places();
    let pressed = core.handle(panel_press(SWITCH, &[], "b1"), now);
    let (at, _, all) = answer_reads(&mut core, pressed, now, |uuid| {
        answer(uuid, &carl_at(Fails))
    });
    let shown = edited(&all);
    assert_eq!(
        preview_of(&shown),
        "### Preview\n\
         **Nobody is below the Coleweight place of their rank.**\n\
         -# Couldn't check the Coleweight of 1 member, so they stay at their rank."
    );
    let page = core.handle(panel_press("auto_ranks:next", &[], "b2"), at);
    assert!(confirms(&page));
}

#[test]
fn the_preview_says_when_nobody_can_lose_a_place() {
    let off = page(on(member_elite_officer()));
    let no_place = page(with_coleweight(on(vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(300), None),
    ])));
    let cases = [
        (
            off,
            "-# Coleweight is off on the Commands page, so nobody can lose a place.",
        ),
        (
            no_place,
            "-# No rank of the ladder asks for a Coleweight place.",
        ),
    ];
    for ((mut core, now), note) in cases {
        let pressed = core.handle(panel_press(SWITCH, &[], "b1"), now);
        assert_eq!(asked(&pressed), []);
        let shown = text(panel_of(&pressed));
        let nobody = "**Nobody is below the Coleweight place of their rank.**";
        assert_eq!(preview_of(&shown), format!("### Preview\n{nobody}\n{note}"));
        assert!(confirms(&pressed));
    }
}

#[test]
fn turning_the_switch_off_needs_no_preview() {
    let (settings, kept) = with_coleweight(on(member_elite_officer()));
    let (mut core, now) = page((settings.with_demote_lost_place(true), kept));
    let pressed = core.handle(panel_press(SWITCH, &[], "b1"), now);
    assert_eq!(
        audits(&pressed),
        [
            "Demotions for a lost place · Members › Automatic ranks\n**Before** · on\n**After** · off"
        ]
    );
}

#[test]
fn the_switch_shows_only_while_automatic_ranks_are_on() {
    for shows in [true, false] {
        let (settings, kept) = with_coleweight(on(member_elite_officer()));
        let (mut core, now) = page((settings.with_auto_ranks(shows), kept));
        let page = core.handle(panel_press("area:auto_ranks", &[], "b1"), now);
        let shown = text(panel_of(&page));
        assert_eq!(
            shown.contains("**↳ Demote for a lost place**"),
            shows,
            "{shown}"
        );
    }
}

#[test]
fn the_preview_leaves_out_an_old_name_and_waits_for_a_failed_lookup() {
    let left_out = "-# The run leaves out Dave, because no player has that name.";
    let waits = "-# Still looking up 1 member, so they're not on the list yet.";
    for (status, line, shows) in [(404, left_out, true), (500, waits, false)] {
        let (mut core, now) = with_places();
        // The page reads the list again a minute after the last one.
        let again = now + Duration::from_secs(60);
        let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t2");
        let opened = core.handle(open, again);
        let (later, _) = read_list(&mut core, opened, again, list_with_dave());
        let name = Fetch::UuidOfName("dave".into());
        core.handle(fetched_with_limit(name, status, "", None), later);
        let pressed = core.handle(panel_press(SWITCH, &[], "b1"), later);
        let (at, _, _) = answer_reads(&mut core, pressed, later, |uuid| answer(uuid, &BOTH));
        let page = core.handle(panel_press("auto_ranks:next", &[], "b2"), at);
        let shown = text(panel_of(&page));
        let steve = "Steve · Officer · SkyBlock API hidden, needs the top 100\n";
        assert!(shown.ends_with(&format!("{steve}{line}")), "{shown}");
        assert_eq!(confirms(&page), shows);
    }
}
