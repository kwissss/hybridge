use super::auto_rank_runs::logged_in_with;
use super::auto_ranks::rule;
use super::coleweight::{at_place, coleweight};
use super::coleweight_ranks::placed;
use super::game_lines::GUILD_MASTER;
use super::lookups::profiles;
use super::members_page::{BRIDGE_ACCOUNT, card_reads_guild, list_of, listed};
use super::next_ranks::{answer_card, asked, member_start, with_guild_data};
use super::player_directory::guild_with;
use super::purge::LONG_AGO;
use super::rank_graces::{carls_grace, demoting};
use super::*;

// Carl is Elite, whose place he lost, and this rank is above. The core is asked 8 seconds after
// the wall clock.
fn guild(officer: RankRule, until: u64) -> (Core, Instant) {
    let rules = vec![member_start(), placed("Elite", 5_000), officer];
    let (settings, kept) = demoting(rules);
    with_guild_data((
        settings,
        Kept {
            ranks_adopted: true,
            given_ranks: vec![GivenRank {
                uuid: CARL,
                rank: "Elite".into(),
            }],
            grace_periods: vec![carls_grace(until, None)],
            last_rank_run: Some(wall(0)),
            ..kept
        },
    ))
}

// The guild line and the card for !nextrank and /nextrank about Carl.
fn both(officer: &RankRule, until: u64, demoted: bool) -> (String, String) {
    let ask = |event: Event| {
        let (mut core, now) = guild(officer.clone(), until);
        if demoted {
            core.handle(line("[MVP] Carl was demoted from Officer to Elite"), now);
        }
        let actions = core.handle(event, now);
        (core, now, actions)
    };
    let (mut core, now, typed) = ask(line("Guild > [MVP] Carl [Elite]: !nextrank"));
    let mut sent = sends_over_time(&mut core, typed, now);
    sent.retain(|action| !matches!(action, Action::SendInGame(line) if line.starts_with("g ")));
    let [Action::SendInGame(line)] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    let line = line.strip_prefix("gc ").unwrap().to_string();
    let (_, _, slash) = ask(asked("Carl"));
    (line, whole_text(&answer_card(slash)))
}

#[test]
fn nextrank_shows_a_running_grace_period_with_the_time_left() {
    let officer = rule("Officer", None, Some(300), None);
    let (line, card) = both(&officer, 561_608, false);
    assert_eq!(
        line,
        "Carl's next rank is Officer, with 231 of 300 days in the guild. Without a Coleweight place in the top 5,000, they lose Elite in 6d 12h."
    );
    assert_eq!(
        card,
        "**Carl**'s next rank is **Officer**.\n\
         ❌ 300 days in the guild (has **231**)\n\
         Without a Coleweight place in the top 5,000, they lose Elite <t:1700561608:R>."
    );
}

#[test]
fn after_the_period_nextrank_names_the_next_run() {
    let officer = rule("Officer", None, Some(300), None);
    let (line, card) = both(&officer, 1, false);
    let loss =
        "Without a Coleweight place in the top 5,000, they lose Elite with the next daily run.";
    assert!(line.ends_with(loss), "{line}");
    assert!(card.ends_with(loss), "{card}");
}

#[test]
fn a_member_without_a_higher_rank_sees_the_grace_period_too() {
    // No rule gives Officer without a condition.
    let officer = rule("Officer", None, None, None);
    let (line, card) = both(&officer, 561_608, false);
    let none = "Carl has the rank Elite, and automatic ranks give no higher one.";
    assert_eq!(
        line,
        format!("{none} Without a Coleweight place in the top 5,000, they lose Elite in 6d 12h.")
    );
    assert_eq!(
        card,
        "**Carl** has the rank **Elite**, and automatic ranks give no higher one.\nWithout a Coleweight place in the top 5,000, they lose Elite <t:1700561608:R>."
    );
}

#[test]
fn a_member_whom_the_check_promotes_loses_nothing() {
    let officer = rule("Officer", None, Some(200), None);
    let (line, _) = both(&officer, 561_608, false);
    assert_eq!(
        line,
        "Carl's next rank is Officer, with 231 of 200 days in the guild. They get Officer now."
    );
}

// A demotion by hand ended the period.
#[test]
fn a_member_whose_period_ended_sees_none() {
    let officer = rule("Officer", None, Some(300), None);
    let (line, _) = both(&officer, 561_608, true);
    assert_eq!(
        line,
        "Carl was demoted, so the officers decide on their next rank."
    );
}

// A member who lost the place of the rank and misses the conditions of the next one.
pub(super) struct Falling<'a> {
    pub(super) name: &'a str,
    pub(super) rank: &'a str,
    pub(super) next: &'a str,
    pub(super) days: u64,
    pub(super) experience: u64,
    // The conditions of the next rank: level, days, guild experience, and place.
    pub(super) needs: [Option<u32>; 4],
    // Seconds after the wall clock.
    pub(super) until: u64,
    // Without a holder, the place of the next rank in the guild is not known.
    pub(super) next_held: bool,
    // Without a holder, the place of the start rank in the guild is not known.
    pub(super) start_held: bool,
}

pub(super) const CARL_FALLS: Falling = Falling {
    name: "Carl",
    rank: "Elite",
    next: "Officer",
    days: 231,
    experience: 90_000,
    needs: [Some(200), Some(300), Some(100_000), Some(100)],
    until: 536_408,
    next_held: true,
    start_held: true,
};

impl Falling<'_> {
    // The guild line and the card for !nextrank and /nextrank. The member has level 188 and place
    // 17,745.
    fn asks(&self) -> (String, String) {
        let Self {
            name, rank, next, ..
        } = *self;
        let typed = line(&format!("Guild > [MVP] {name} [{rank}]: !nextrank"));
        let (mut core, now, typed) = self.answers(typed);
        let sent = sends_over_time(&mut core, typed, now);
        let start = format!("gc {name}'s next rank is {next}");
        let game = sent.iter().find_map(|action| match action {
            Action::SendInGame(line) if line.starts_with(&start) => line.strip_prefix("gc "),
            _ => None,
        });
        let (_, _, slash) = self.answers(asked(name));
        let line = game.unwrap_or_else(|| panic!("{sent:?}"));
        (line.into(), whole_text(&answer_card(slash)))
    }

    fn answers(&self, question: Event) -> (Core, Instant, Vec<Action>) {
        let (mut core, now) = self.starts();
        let mut actions = core.handle(question, now);
        for answer in Self::reads() {
            actions.extend(core.handle(answer, now));
        }
        (core, now, actions)
    }

    pub(super) fn reads() -> [Event; 2] {
        [
            fetched(profiles(CARL), &auto_ranks::profile(CARL, 18_850)),
            fetched(coleweight(CARL), &at_place(17_745)),
        ]
    }

    pub(super) fn starts(&self) -> (Core, Instant) {
        let [level, days, experience, place] = self.needs;
        let next = RankRule {
            global_place: place,
            ..rule(self.next, experience, days, level)
        };
        let (settings, kept) = demoting(vec![member_start(), placed(self.rank, 5_000), next]);
        let names = [(CARL, self.name, LONG_AGO), (STEVE, "Steve", LONG_AGO)];
        let kept = Kept {
            ranks_adopted: true,
            given_ranks: vec![GivenRank {
                uuid: CARL,
                rank: self.rank.into(),
            }],
            grace_periods: vec![GracePeriod {
                rank: self.rank.into(),
                ..carls_grace(self.until, None)
            }],
            last_rank_run: Some(wall(0)),
            join_dates: auto_ranks::joined_days_ago(&[(CARL, self.days)]),
            player_names: seen_members(&names).player_names,
            ..kept
        };
        let mut rows = vec![
            line("                             -- Guild Master --"),
            listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        ];
        if self.next_held {
            rows.push(line(&format!(
                "                             -- {} --",
                self.next
            )));
            rows.push(listed("[VIP] Steve ●  ", &[false]));
        }
        rows.extend([
            line(&format!("                             -- {} --", self.rank)),
            listed(&format!("[MVP] {} ●  ", self.name), &[false]),
        ]);
        if self.start_held {
            rows.push(line("                             -- Member --"));
            rows.push(listed("[MVP+] Alex ●  ", &[false]));
        }
        let (mut core, now, _) = logged_in_with((settings, kept), &GUILD_MASTER, list_of(rows));
        let joined = 1_700_000_000_000 - self.days * 86_400_000;
        let guild = guild_with(&[(BRIDGE_ACCOUNT, 0), (CARL, self.experience)])
            .replace("1680000000000", &joined.to_string());
        let read = fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild);
        card_reads_guild(&mut core, read, now);
        (core, now)
    }
}

#[test]
fn a_game_line_that_is_too_long_shortens_the_loss_and_the_card_keeps_it_whole() {
    let (line, card) = CARL_FALLS.asks();
    assert_eq!(
        line,
        "Carl's next rank is Officer, with SkyBlock level 188 of 200, 231 of 300 days, 90,000 of 100,000 guild experience, and Coleweight place 17,745 (needs the top 100). They may lose Elite in 6d 5h."
    );
    assert_eq!(
        card,
        "**Carl**'s next rank is **Officer**.\n\
         ❌ SkyBlock level 200 (has **188**)\n\
         ❌ 300 days in the guild (has **231**)\n\
         ❌ 100,000 guild experience in 7 days (has **90,000**)\n\
         ❌ Top 100 in Coleweight (is **#17,745**)\n\
         Without a Coleweight place in the top 5,000, they lose Elite <t:1700536408:R>."
    );
}

// The second try of a repeated line has room for 211 characters and its ending. The whole line
// takes 211 with a next rank of 10 letters, and 212 with one of 11.
#[test]
fn the_longest_game_line_that_fits_twice_keeps_the_whole_loss() {
    for (next, loss) in [
        (
            "Cdefghijkl",
            "Without a Coleweight place in the top 5,000, they lose Elite in 6d 5h.",
        ),
        ("Cdefghijklm", "They may lose Elite in 6d 5h."),
    ] {
        let (line, _) = Falling {
            next,
            needs: [Some(200), Some(300), None, Some(5)],
            ..CARL_FALLS
        }
        .asks();
        assert_eq!(
            line,
            format!(
                "Carl's next rank is {next}, with SkyBlock level 188 of 200, 231 of 300 days in the guild, and Coleweight place 17,745 (needs the top 5). {loss}"
            )
        );
    }
}

#[test]
fn the_shortened_loss_fits_with_large_values() {
    let (line, _) = Falling {
        name: "Abcdefghijklmnop",
        rank: "Bcdefghij",
        next: "Cdefghijklmnopqr",
        days: 1_234,
        experience: 1_234_567,
        needs: [Some(500), Some(2_000), Some(2_500_000), Some(1_000)],
        until: 601_208,
        ..CARL_FALLS
    }
    .asks();
    let whole = "Abcdefghijklmnop's next rank is Cdefghijklmnopqr, with SkyBlock level 188 of 500, 1,234 of 2,000 days, 1,234,567 of 2,500,000 guild experience, and Coleweight place 17,745 (needs the top 1,000). They may lose Bcdefghij in 6d 23h.";
    assert!(whole.len() <= 252);
    assert_eq!(line, whole);
}

#[test]
fn after_the_period_the_shortened_loss_names_what_it_waits_for() {
    for (start_held, loss) in [
        (true, "They may lose Elite with the next daily run."),
        (
            false,
            "They may lose Elite once Hybridge knows the guild's ranks.",
        ),
    ] {
        let (line, _) = Falling {
            until: 1,
            start_held,
            ..CARL_FALLS
        }
        .asks();
        assert!(
            line.ends_with(&format!("(needs the top 100). {loss}")),
            "{line}"
        );
    }
}
