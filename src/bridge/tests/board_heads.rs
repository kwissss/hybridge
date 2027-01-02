// The heads in the lists with places, on the private cards and the answers.
use super::coleweight_top::{guild_of, guild_of_13};
use super::competition_full_standings::{ended_with, pressed, result_of};
use super::head_emojis::{head, listed, uploaded};
use super::interaction_answers::slash_with;
use super::player_links::uuid_for;
use super::*;

const READER: u64 = 7;
pub(super) const BLANK: &str = "<:blank:950>";

// The head emoji with the number, without the wide space after it.
pub(super) fn emoji(uuid: PlayerUuid, id: u64) -> String {
    head(uuid, id).trim_end().into()
}

// The app has these heads and the blank mark.
pub(super) fn emojis_of(heads: &[(PlayerUuid, u64)]) -> [Event; 2] {
    let heads: Vec<(&str, u64)> = (heads.iter())
        .map(|(uuid, id)| (uuid.as_str(), *id))
        .collect();
    let blank = Event::MarkUploaded {
        mark: Mark::Blank,
        emoji: NonZeroU64::new(950),
    };
    [listed(&heads), blank]
}

fn narrow(letter: char) -> Option<f64> {
    match letter {
        '\u{2004}' => Some(1.0 / 3.0),
        '\u{2005}' => Some(1.0 / 4.0),
        '\u{2006}' => Some(1.0 / 6.0),
        _ => None,
    }
}

// The text without the spaces that set the heads in one line.
pub(super) fn plain_places(text: &str) -> String {
    text.chars().filter(|&one| narrow(one).is_none()).collect()
}

// The width of a digit in Discord in em, measured in screenshots.
fn digit(letter: char) -> f64 {
    match letter {
        '0' => 0.59,
        '1' => 0.34,
        '2' => 0.50,
        '3'..='6' | '9' => 0.53,
        '7' => 0.46,
        '8' => 0.51,
        _ => panic!("{letter}"),
    }
}

// The places of the rows, each with the width of its digits, its spaces, and how many it has.
pub(super) fn widths(rows: &str) -> Vec<(u32, f64, f64, usize)> {
    let rows = rows.lines().map(|row| {
        let (place, _) = row.split_once(' ').unwrap();
        let place = place.strip_prefix('#').unwrap();
        let digits = place.trim_end_matches(|one| narrow(one).is_some());
        let spaces: Vec<f64> = place.chars().filter_map(narrow).collect();
        (
            digits.parse().unwrap(),
            digits.chars().map(digit).sum(),
            spaces.iter().sum(),
            spaces.len(),
        )
    });
    rows.collect()
}

// The heads can stand in one line only if some width is within 0.05 em of each row's, and it is
// at least the one of the widest place.
pub(super) fn stands_in_one_line(rows: &[(u32, f64, f64, usize)]) {
    let total = |row: &(u32, f64, f64, usize)| row.1 + row.2;
    let least = rows.iter().map(total).fold(f64::MAX, f64::min);
    let most = rows.iter().map(total).fold(0.0, f64::max);
    let widest = rows.iter().map(|row| row.1).fold(0.0, f64::max);
    assert!(most - least <= 0.1, "{rows:?}");
    assert!(least + 0.05 >= widest, "{rows:?}");
    assert!(rows.iter().all(|row| row.3 <= 4), "{rows:?}");
}

pub(super) fn stand_in_one_line(rows: &str) {
    stands_in_one_line(&widths(rows));
}

// Every place of a full guild, over the pages of the full standings.
#[test]
fn the_heads_stand_in_one_line_on_each_page_with_at_most_four_spaces() {
    let (mut core, now) = guild_of(125, |index| format!("Member{index:03}"), |_, _| {});
    let mut card = pressed(&mut core, "standings:weights", READER, now);
    let mut places = Vec::new();
    for _ in 0..7 {
        let rows = widths(&card.sections[1]);
        stands_in_one_line(&rows);
        places.extend(rows.iter().map(|row| row.0));
        card = pressed(&mut core, "standings:weights:500:next", READER, now);
    }
    assert_eq!(places, (1..=125).collect::<Vec<u32>>());
}

#[test]
fn the_medals_have_no_narrow_spaces_and_the_places_below_them_have_one_line() {
    let (mut core, now) = ended_with(45);
    let page = pressed(&mut core, "standings:1", 9, now);
    let rows: Vec<&str> = page.sections[1].lines().collect();
    let medals = rows[..3].join("\n");
    assert_eq!(medals, plain_places(&medals));
    stands_in_one_line(&widths(&rows[3..].join("\n")));
    let card = result_of(&mut core, now);
    assert_eq!(card.sections[0], plain_places(&card.sections[0]));
    stands_in_one_line(&widths(&card.sections[1].replace("-# ", "")));
}

pub(super) fn uploads(actions: &[Action]) -> Vec<PlayerUuid> {
    let uploads = actions.iter().filter_map(|action| match action {
        Action::UploadHeadEmoji { uuid, .. } => Some(*uuid),
        _ => None,
    });
    uploads.collect()
}

fn private_card(actions: &[Action]) -> Card {
    let card = actions.iter().find_map(|action| match action {
        Action::Respond {
            response: Response::PrivateCard(card) | Response::UpdateCard(card),
            ..
        } => Some(card.clone()),
        _ => None,
    });
    card.unwrap()
}

#[test]
fn a_private_page_asks_for_its_missing_heads_and_has_them_when_it_opens_again() {
    let (mut core, now) = ended_with(45);
    let own = uuid_for("Player034");
    let other = uuid_for("Player021");
    for event in emojis_of(&[(own, 34)]) {
        core.handle(event, now);
    }
    let open = || super::player_links::press("standings:1", READER);
    let actions = core.handle(open(), now);
    let card = private_card(&actions);
    let rows = plain_places(&card.sections[1]);
    let rows: Vec<&str> = rows.lines().collect();
    assert_eq!(rows[0], format!("#21 {BLANK} **Player021** · 180"));
    assert_eq!(
        rows[13],
        format!("#34 {} **Player034** · 167 ← you", emoji(own, 34))
    );
    // Only the heads of this page upload, each one once.
    assert_eq!(uploads(&actions).len(), 19);
    assert_eq!(uploads(&core.handle(open(), now)), []);
    // The card of a member gets no edit.
    let filled = core.handle(uploaded(other, Some(21)), now);
    assert_eq!(without_saves(filled), []);
    assert_eq!(without_saves(core.handle(Event::Tick, now)), []);
    // A head that can't be uploaded keeps the blank mark.
    let failed = uuid_for("Player022");
    core.handle(uploaded(failed, None), now);
    let again = private_card(&core.handle(open(), now));
    let rows = plain_places(&again.sections[1]);
    let rows: Vec<&str> = rows.lines().collect();
    assert_eq!(
        rows[0],
        format!("#21 {} **Player021** · 180", emoji(other, 21))
    );
    assert_eq!(rows[1], format!("#22 {BLANK} **Player022** · 179"));
}

#[test]
fn a_turned_page_asks_for_its_own_heads() {
    let (mut core, now) = ended_with(45);
    for event in emojis_of(&[]) {
        core.handle(event, now);
    }
    core.handle(super::player_links::press("standings:1", READER), now);
    let turned = core.handle(
        super::player_links::press("standings:1:500:next", READER),
        now,
    );
    let expected: Vec<PlayerUuid> = (41..=45)
        .map(|index| uuid_for(&format!("Player{index:03}")))
        .collect();
    assert_eq!(uploads(&turned), expected);
}

fn answer(core: &mut Core, period: &str, now: Instant) -> Card {
    let event = slash_with(OTHER_CHANNEL, "coleweighttop", &[period]);
    let actions = core.handle(event, now);
    let card = actions.into_iter().find_map(|action| match action {
        Action::Respond {
            response: Response::Card(card),
            ..
        } => Some(card),
        _ => None,
    });
    card.unwrap()
}

// A guild of 13 that gained 1 to 13 Coleweight, with the member with ID 7 in the last place, and
// with the head of the first one.
fn guild_with_gains() -> (Core, Instant) {
    let day = Duration::from_secs(86_400);
    let mut first = ALEX;
    let (mut core, now) = guild_of_13(|members, kept| {
        first = members[12];
        kept.links = vec![Link {
            discord: NonZeroU64::new(READER).unwrap(),
            uuid: members[0],
        }];
        let rows = members.iter().zip(1_u32..).flat_map(|(uuid, times)| {
            let row = |at, since, gain| ColeweightGain {
                uuid: *uuid,
                at,
                since,
                gain,
            };
            [
                row(wall(0) - day * 31, None, 0.0),
                row(wall(0), Some(wall(0) - day), f64::from(times)),
            ]
        });
        kept.coleweight.gains = rows.collect();
    });
    for event in emojis_of(&[(first, 13)]) {
        core.handle(event, now);
    }
    (core, now)
}

#[test]
fn coleweighttop_is_a_board_with_heads() {
    let first = player_uuid(&format!("{:032x}", 13));
    let first = emoji(first, 13);
    let read = "<t:1700000000:R>";
    let gained = "The guild gained 91 Coleweight · ";
    for (period, button, title, gained, own) in [
        ("", "weights", "", "", "with 1 Coleweight"),
        ("week", "week", " · last 7 days", gained, "with a gain of 1"),
        (
            "month",
            "month",
            " · last 30 days",
            gained,
            "with a gain of 1",
        ),
    ] {
        let (mut core, now) = guild_with_gains();
        let card = answer(&mut core, period, now);
        assert_eq!(card.sections[0], format!("### Coleweight top{title}"));
        let rows = plain_places(&card.sections[1]);
        let rows: Vec<&str> = rows.lines().collect();
        assert_eq!(rows.len(), 10);
        assert_eq!(rows[0], format!("#1 {first} **player\\_13** · 13"));
        assert_eq!(rows[9], format!("#10 {BLANK} **player\\_04** · 4"));
        stands_in_one_line(&widths(&card.sections[1]));
        assert_eq!(
            card.sections[2],
            format!("-# {gained}3 more members · Last daily read {read}")
        );
        assert_eq!(card.sections.len(), 3);

        let page = pressed(&mut core, &format!("standings:{button}"), READER, now);
        assert_eq!(
            page.sections[0],
            format!("### Coleweight top{title}\nYou are **#13** {own}.")
        );
        let rows = plain_places(&page.sections[1]);
        let rows: Vec<&str> = rows.lines().collect();
        assert_eq!(rows.len(), 13);
        assert_eq!(rows[0], format!("#1 {first} **player\\_13** · 13"));
        assert_eq!(rows[12], format!("#13 {BLANK} **player\\_01** · 1 ← you"));
        assert_eq!(
            page.sections[2],
            format!("-# The last daily read was {read}.")
        );
    }
}
