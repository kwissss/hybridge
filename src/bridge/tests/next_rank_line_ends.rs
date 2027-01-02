// The line of !nextrank, whose end says that the member gets or may lose a rank. Hypixel refuses the
// first try as a repeat, and the second one has room for 211 characters and its ending.
use super::auto_ranks::rule;
use super::coleweight_next_rank_lines::{climbing, level_and_place_read};
use super::next_ranks::{answer_card, asked};
use super::rank_grace_next_ranks::{CARL_FALLS, Falling};
use super::*;

// The tries of the line in guild chat. The bridge can give a rank in between.
fn chat_tries(core: &mut Core, question: Event, reads: Vec<Event>, now: Instant) -> Vec<String> {
    let mut actions = core.handle(question, now);
    for read in reads {
        actions.extend(core.handle(read, now));
    }
    let mut tries = Vec::new();
    for second in 1..=20 {
        let at = now + Duration::from_secs(second);
        let mut next = Vec::new();
        for action in actions {
            let Action::SendInGame(sent) = action else {
                continue;
            };
            let Some(text) = sent.strip_prefix("gc ") else {
                continue;
            };
            let answer = if tries.is_empty() {
                line(REPEAT)
            } else {
                echo(text)
            };
            tries.push(text.to_string());
            next.extend(core.handle(answer, at));
        }
        next.extend(core.handle(Event::Tick, at));
        actions = next;
    }
    tries
}

fn assert_whole_twice(tries: &[String], line: &str) {
    let [first, second] = tries else {
        panic!("not two tries: {tries:?}");
    };
    assert_eq!(first, line);
    let ending = second.strip_prefix(&format!("{line} "));
    let dots = ending.is_some_and(|dots| !dots.is_empty() && dots.chars().all(|c| c == '.'));
    assert!(dots, "{second}");
}

fn falls(falling: &Falling) -> Vec<String> {
    let (mut core, now) = falling.starts();
    let typed = format!(
        "Guild > [MVP] {} [{}]: !nextrank",
        falling.name, falling.rank
    );
    chat_tries(&mut core, line(&typed), Falling::reads().into(), now)
}

// Alex has level 188, 231 days, 60,000 guild experience, and place 17,745, and misses each
// condition of this next rank. The officer rank has only a condition that he meets.
fn rises(name: &str, next: &str) -> (Core, Instant) {
    let next_rule = RankRule {
        global_place: Some(100),
        ..rule(next, Some(250_000), Some(1_000), Some(500))
    };
    climbing(
        name,
        next,
        vec![next_rule, rule("Officer", None, Some(200), None)],
    )
}

fn rise_tries(name: &str, next: &str) -> Vec<String> {
    let (mut core, now) = rises(name, next);
    let typed = line(&format!("Guild > [MVP+] {name} [Member]: !nextrank"));
    chat_tries(&mut core, typed, level_and_place_read(), now)
}

#[test]
fn a_member_who_meets_no_condition_reads_on_both_tries_that_they_may_lose_their_rank() {
    assert_whole_twice(
        &falls(&CARL_FALLS),
        "Carl's next rank is Officer, with SkyBlock level 188 of 200, 231 of 300 days, 90,000 of 100,000 guild experience, and Coleweight place 17,745 (needs the top 100). They may lose Elite in 6d 5h.",
    );
}

#[test]
fn a_member_who_meets_no_condition_reads_on_both_tries_that_they_get_a_rank() {
    for (name, next) in [
        ("Abcdefghijklm", "Veteran"),
        ("WWWWWWWWWWWWWWWW", "Bcdefghijklmnopq"),
    ] {
        assert_whole_twice(
            &rise_tries(name, next),
            &format!(
                "{name}'s next rank is {next}, with SkyBlock level 188 of 500, 231 of 1,000 days, 60,000 of 250,000 guild experience, and Coleweight place 17,745 (needs the top 100). They get Officer now."
            ),
        );
    }
}

// The whole line takes 211 characters with a rank of 2 letters, and 212 with one of 3.
#[test]
fn a_line_that_fits_twice_keeps_all_its_words() {
    let name = "Abcdefghijk";
    for (next, days, experience) in [
        (
            "Cd",
            "231 of 1,000 days in the guild",
            "60,000 of 250,000 guild experience in 7 days",
        ),
        (
            "Cde",
            "231 of 1,000 days",
            "60,000 of 250,000 guild experience",
        ),
    ] {
        assert_whole_twice(
            &rise_tries(name, next),
            &format!(
                "{name}'s next rank is {next}, with SkyBlock level 188 of 500, {days}, {experience}, and Coleweight place 17,745 (needs the top 100). They get Officer now."
            ),
        );
    }
}

// Nobody holds the next rank or the start rank, and the guild data does not name the ranks. The
// grace period is over, and the demotion waits for the ranks. The whole line takes 221 characters.
#[test]
fn without_the_guilds_ranks_the_member_reads_on_both_tries_that_they_may_lose_their_rank() {
    let falling = Falling {
        name: "Abcdefghijklmnop",
        rank: "Bcdefghijklmnopq",
        until: 1,
        next_held: false,
        start_held: false,
        ..CARL_FALLS
    };
    let unread = "Hybridge couldn't read the guild's ranks, so Abcdefghijklmnop's next rank isn't known. Try again in 5 minutes.";
    assert_whole_twice(
        &falls(&falling),
        &format!("{unread} They may lose Bcdefghijklmnopq once Hybridge knows the guild's ranks."),
    );
    let (mut core, now) = falling.starts();
    let mut actions = core.handle(asked(falling.name), now);
    for read in Falling::reads() {
        actions.extend(core.handle(read, now));
    }
    assert_eq!(
        whole_text(&answer_card(actions)),
        format!(
            "{}\nWithout a Coleweight place in the top 5,000, they lose Bcdefghijklmnopq once Hybridge knows the guild's ranks.",
            unread.replace(falling.name, "**Abcdefghijklmnop**")
        )
    );
}

#[test]
fn without_the_guilds_ranks_a_loss_that_fits_twice_stays_whole() {
    let falling = Falling {
        next_held: false,
        ..CARL_FALLS
    };
    assert_whole_twice(
        &falls(&falling),
        "Hybridge couldn't read the guild's ranks, so Carl's next rank isn't known. Try again in 5 minutes. Without a Coleweight place in the top 5,000, they lose Elite in 6d 5h.",
    );
}
