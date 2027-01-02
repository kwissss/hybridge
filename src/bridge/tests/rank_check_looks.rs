// The officers' card after the daily rank check, and the direct messages to its members, as whole
// cards.
use super::auto_rank_runs::read_list;
use super::coleweight::{at_place, coleweight, hidden};
use super::coleweight_ranks::{answer_reads, member_elite_officer};
use super::head_emojis::{head, listed};
use super::link_message_progress as progress;
use super::members_page::{self, feed, list_of};
use super::next_rank_promotions::check;
use super::notice_dms::{dm, on_server};
use super::offers::dm_ref;
use super::player_links::{directory_knows, link, press, uuid_for};
use super::rank_graces::demoting;
use super::*;

const TITLE: &str = "### Members who no longer meet their rank";
const WARNED: &str = "-# They lose the rank in 7 days";
const DEMOTED: &str = "-# They moved to a lower rank";

// Linked members of the rank Elite who miss its place, and members whom the bridge demoted from
// Elite to Member before it restarted. The first member list confirms these demotions.
struct Check {
    warned: Vec<String>,
    demoted: Vec<String>,
    hidden: bool,
    guild: Option<&'static str>,
    // Members without a link, by name.
    unlinked: &'static [&'static str],
}

impl Check {
    fn of(warned: &[&str], demoted: &[&str]) -> Self {
        let owned = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        Self {
            warned: owned(warned),
            demoted: owned(demoted),
            hidden: false,
            guild: Some("Moonlit_Harbor"),
            unlinked: &[],
        }
    }

    fn many(warned: usize, demoted: usize) -> Self {
        let names = |start: &str, count| (1..=count).map(|n| format!("{start}{n:02}")).collect();
        Self {
            warned: names("Warned_Player_", warned),
            demoted: names("Moved_Player__", demoted),
            ..Self::of(&[], &[])
        }
    }

    fn names(&self) -> Vec<&str> {
        let names = self.warned.iter().chain(&self.demoted);
        names.map(String::as_str).collect()
    }

    fn list(&self) -> Vec<Event> {
        let row = |names: &[String]| {
            let shown: String = names.iter().map(|name| format!("{name} ●  ")).collect();
            members_page::listed(&shown, &vec![false; names.len()])
        };
        let mut rows = vec![
            line("                             -- Guild Master --"),
            members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        ];
        // Alex shows the rank Member to a check that demotes nobody.
        let members = [&self.demoted[..], &["Alex".into()]].concat();
        for (rank, names) in [("Elite", &self.warned), ("Member", &members)] {
            if !names.is_empty() {
                rows.push(line(&format!("                             -- {rank} --")));
                rows.push(row(names));
            }
        }
        let list = list_of(rows).into_iter();
        list.filter_map(|event| match event {
            Event::ChatLine(chat) if chat.text.starts_with("Guild Name:") => {
                (self.guild).map(|name| line(&format!("Guild Name: {name}")))
            }
            event => Some(event),
        })
        .collect()
    }

    fn kept(&self) -> (Settings, Kept) {
        let (settings, kept) = demoting(member_elite_officer());
        let names = self.names();
        let links = (names.iter().zip(1..))
            .filter(|(name, _)| !self.unlinked.contains(name))
            .map(|(name, member)| link(member, name))
            .collect();
        let demotion = |name: &String| PendingDemotion {
            uuid: uuid_for(name),
            from: "Elite".into(),
            to: "Member".into(),
            needed: 5_000,
            place: (!self.hidden).then_some(5_431),
        };
        let kept = Kept {
            links,
            player_names: directory_knows(&[&names[..], &["Alex"]].concat()),
            pending_demotions: self.demoted.iter().map(demotion).collect(),
            ..kept
        };
        (settings, kept)
    }

    // The actions of the login and of the run after it. Every member has the head 77.
    fn ran(&self, heads: bool) -> (Core, Instant, Vec<Action>) {
        let (mut core, now) = connected_core_with(self.kept());
        core.handle(Event::Connected(Side::Discord), now);
        core.handle(on_server(true), now);
        core.handle(account_login("TIDEWATERRRRRRRR"), now);
        if heads {
            let uuids: Vec<PlayerUuid> = self.names().into_iter().map(uuid_for).collect();
            let heads: Vec<(&str, u64)> = uuids.iter().map(|uuid| (uuid.as_str(), 77)).collect();
            core.handle(listed(&heads), now);
        }
        let started = feed(&mut core, self.list(), now);
        if self.warned.is_empty() {
            return (core, now, started);
        }
        for text in GUILD_MASTER {
            core.handle(line(text), now);
        }
        // The guild info names the guild too. Without a name, its answer is empty.
        let later = guild_info_sent(&mut core, now);
        for (at, text) in queries::INFO.iter().enumerate() {
            let shown = match at {
                0 => Some(*text),
                1 => self.guild,
                _ => self.guild.and(Some(*text)),
            };
            if let Some(text) = shown.or_else(|| text.starts_with("---").then_some(text)) {
                core.handle(line(text), now + Duration::from_secs(1));
            }
        }
        let (mut all, started): (Vec<Action>, Vec<Action>) = (started.into_iter())
            .partition(|action| matches!(action, Action::Save(_) | Action::Post { .. }));
        let (later, listed) = read_list(&mut core, started, later, self.list());
        let place = if self.hidden {
            hidden()
        } else {
            at_place(5_431)
        };
        let (end, _, ran) = answer_reads(&mut core, listed, later, |uuid| {
            fetched(coleweight(uuid), &place)
        });
        all.extend(ran);
        (core, end, all)
    }

    // Discord refuses the first `refused` direct messages.
    fn card(&self, refused: usize) -> Card {
        let (mut core, now, ran) = self.ran(true);
        let mut all = Vec::new();
        for (index, (tag, ..)) in dms(&ran).into_iter().enumerate() {
            let message = (index >= refused).then(dm_ref);
            all.extend(core.handle(Event::Posted { tag, message }, now));
        }
        all.extend(core.handle(Event::Tick, now));
        let mut cards = (ran.into_iter().chain(all)).filter_map(|action| match action {
            Action::PostCard { channel, card } if channel == OFFICER_CHANNEL => Some(card),
            _ => None,
        });
        let card = cards.next().expect("the officers' card");
        assert_eq!(cards.next(), None);
        card
    }
}

fn dms(actions: &[Action]) -> Vec<(PostTag, u64, &Card)> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Post {
                tag,
                post: Post::Dm { member, card },
            } => Some((*tag, member.get(), card)),
            _ => None,
        })
        .collect()
}

fn row(name: &str, rest: &str) -> String {
    let shown = name.replace('_', "\\_");
    format!("{}**{shown}** · {rest}", head(uuid_for(name), 77))
}

fn notice(sections: Vec<String>) -> Card {
    Card::new(YELLOW, None, sections, Vec::new())
}

#[test]
fn the_officers_see_each_list_alone_and_both() {
    let warned = |rest: &str| {
        let rows = ["_Bob_", "Carl"].map(|name| row(name, rest));
        format!("{WARNED}\n{}", rows.join("\n"))
    };
    let demoted = format!("{DEMOTED}\n{}", row("Dave", "Elite → Member"));
    let hidden = Check {
        hidden: true,
        ..Check::of(&["_Bob_", "Carl"], &[])
    };
    for (check, sections) in [
        (Check::of(&["_Bob_", "Carl"], &[]), vec![warned("Elite")]),
        (hidden, vec![warned("Elite · SkyBlock API hidden")]),
        (Check::of(&[], &["Dave"]), vec![demoted.clone()]),
        (
            Check::of(&["_Bob_", "Carl"], &["Dave"]),
            vec![warned("Elite"), demoted],
        ),
    ] {
        let title = vec![TITLE.to_string()];
        assert_eq!(check.card(0), notice([title, sections].concat()));
    }
}

#[test]
fn the_officers_read_who_got_no_direct_message() {
    let names = ["_Bob_", "Carl", "Dave"];
    for (refused, unlinked, text) in [
        (1, &[][..], "\\_Bob\\_ a DM."),
        (2, &[], "a DM to \\_Bob\\_ and Carl."),
        (3, &[], "a DM to \\_Bob\\_, Carl, and Dave."),
        (0, &["Carl"], "Carl a DM."),
        (1, &["Carl", "Dave"], "a DM to \\_Bob\\_, Carl, and Dave."),
    ] {
        let check = Check {
            unlinked,
            ..Check::of(&names, &[])
        };
        let last = check.card(refused).sections.pop();
        let expected = format!("-# Hybridge couldn't send {text}");
        assert_eq!(last, Some(expected), "{refused} {unlinked:?}");
    }
}

#[test]
fn at_most_10_members_without_a_direct_message_have_a_name_there() {
    let names = |count: usize| {
        let names = (1..=count).map(|n| format!("Warned\\_Player\\_{n:02}"));
        names.collect::<Vec<_>>().join(", ")
    };
    for (refused, end) in [
        (10, format!("{}, and Warned\\_Player\\_10.", names(9))),
        (11, format!("{}, and 1 more.", names(10))),
        (14, format!("{}, and 4 more.", names(10))),
    ] {
        let sections = Check::many(14, 0).card(refused).sections;
        let expected = format!("-# Hybridge couldn't send a DM to {end}");
        assert_eq!(sections.last(), Some(&expected), "{refused}");
    }
}

// With a head of 56 characters and the space after it, a row of the first list has 88 characters
// with its line break, and one of the second list has 98.
#[test]
fn a_card_that_is_too_long_leaves_out_lines_and_counts_them() {
    let (warned_row, demoted_row) = (
        |n| row(&format!("Warned_Player_{n:02}"), "Elite"),
        |n| row(&format!("Moved_Player__{n:02}"), "Elite → Member"),
    );
    let list = |heading: &str, row: &dyn Fn(usize) -> String, shown: usize, left: usize| {
        let mut lines = vec![heading.to_string()];
        lines.extend((1..=shown).map(row));
        if left > 0 {
            lines.push(format!("and {left} more."));
        }
        lines.join("\n")
    };
    let without_dm = |names: &str| format!("-# Hybridge couldn't send a DM to {names}.");
    let eleven = (1..=10).map(|n| format!("Moved\\_Player\\_\\_{n:02}"));
    let eleven = without_dm(&format!(
        "{}, and 1 more",
        eleven.collect::<Vec<_>>().join(", ")
    ));
    for (warned, demoted, refused, sections) in [
        // Every line fits.
        (44, 0, 0, vec![list(WARNED, &warned_row, 44, 0)]),
        // 41 + 31 characters of headings, 44 rows, and "and 11 more." below its line break.
        (55, 0, 0, vec![list(WARNED, &warned_row, 44, 11)]),
        // No line of the second list fits, so its heading is left out too.
        (55, 9, 0, vec![list(WARNED, &warned_row, 44, 20)]),
        (44, 9, 0, vec![list(WARNED, &warned_row, 44, 9)]),
        (
            10,
            45,
            0,
            vec![
                list(WARNED, &warned_row, 10, 0),
                list(DEMOTED, &demoted_row, 30, 15),
            ],
        ),
        // The sentence about the direct messages stays.
        (
            10,
            45,
            11,
            vec![
                list(WARNED, &warned_row, 10, 0),
                list(DEMOTED, &demoted_row, 28, 17),
                eleven,
            ],
        ),
    ] {
        let card = Check::many(warned, demoted).card(refused);
        let case = format!("{warned} {demoted} {refused}");
        assert_eq!(
            card,
            notice([vec![TITLE.to_string()], sections].concat()),
            "{case}"
        );
        let length: usize = card.sections.iter().map(|text| text.chars().count()).sum();
        assert!(length <= 4_000, "{case}: {length}");
    }
}

fn progress_button() -> Button {
    Button {
        id: "link-message:rank".into(),
        label: "Check my progress",
        kind: ButtonKind::Grey,
        emoji: None,
        disabled: false,
    }
}

fn direct_message(color: u32, text: &str) -> Card {
    let account = format!(
        "-# Linked account · {} \\_Bob\\_",
        head(uuid_for("_Bob_"), 77).trim_end()
    );
    dm(color, true, &[text, &account], vec![progress_button()])
}

#[test]
fn a_member_reads_what_the_rank_needs_and_how_to_keep_it() {
    for (guild, shown) in [
        (Some("Moonlit_Harbor"), "Moonlit\\_Harbor"),
        (None, "the guild"),
    ] {
        for (hidden, why, what) in [
            (false, "you are #5,431", "get back into the top 5,000"),
            (
                true,
                "your SkyBlock API is hidden, so Hybridge can't see your place",
                "turn the API on",
            ),
        ] {
            let check = Check {
                hidden,
                guild,
                ..Check::of(&["_Bob_"], &[])
            };
            let (_, _, ran) = check.ran(true);
            let text = format!(
                "### You may lose your guild rank in {shown}\n\
                 The rank Elite needs a place in the top 5,000 in Coleweight, but {why}.\n\
                 To keep the rank, {what} by <t:1700604802:f>, <t:1700604802:R>."
            );
            let sent = dms(&ran);
            let [(_, 1, card)] = sent[..] else {
                panic!("{sent:?}");
            };
            assert_eq!(*card, direct_message(YELLOW, &text), "{guild:?} {hidden}");
        }
    }
}

#[test]
fn a_member_reads_why_the_rank_is_gone() {
    for (guild, shown) in [
        (Some("Moonlit_Harbor"), "Moonlit\\_Harbor"),
        (None, "the guild"),
    ] {
        for (hidden, why) in [
            (false, "you are #5,431"),
            (true, "your SkyBlock API is hidden"),
        ] {
            let check = Check {
                hidden,
                guild,
                ..Check::of(&[], &["_Bob_"])
            };
            let (_, _, ran) = check.ran(true);
            let text = format!(
                "### Your guild rank in {shown} is now Member\n\
                 You lost the rank Elite, because it needs a place in the top 5,000 in \
                 Coleweight and {why}."
            );
            let sent = dms(&ran);
            let [(_, 1, card)] = sent[..] else {
                panic!("{sent:?}");
            };
            assert_eq!(*card, direct_message(RED, &text), "{guild:?} {hidden}");
        }
    }
}

// A core that sent no direct message stands for the bridge after a restart. Member 7 is in the
// guild, member 8 left it, and member 9 has no link.
#[test]
fn the_button_in_a_direct_message_answers_the_member_after_a_restart() {
    let (_, _, ran) = Check::of(&["_Bob_"], &[]).ran(false);
    let button = dms(&ran)[0].2.buttons[0].id.clone();
    let core = || progress::listed(progress::with_links("OldSteve"), no_player);
    let pressed = |member| {
        let (mut core, now) = core();
        let Event::Press(pressed) = press(&button, member) else {
            unreachable!();
        };
        let in_dm = Event::Press(Press {
            server: None,
            ..pressed
        });
        progress::last_card(&check(&mut core, in_dm, &progress::level_200, now))
    };
    assert_eq!(pressed(7), progress::typed("nextrank", 7, core()));
    assert_eq!(pressed(8), progress::typed("requirements", 8, core()));
    let text = "The guild asks for SkyBlock level 200. Link your Minecraft account to see how you compare.";
    assert_eq!(pressed(9).sections, [text]);
}

pub(super) fn samples() -> [Card; 3] {
    let card = Check::of(&["_Bob_", "Carl"], &["Dave"]).card(1);
    let both = Check::of(&["_Bob_"], &["Carl"]);
    let (_, _, ran) = both.ran(true);
    let sent = dms(&ran);
    let [demoted, warned] = sent[..] else {
        panic!("{sent:?}");
    };
    [card, warned.2.clone(), demoted.2.clone()]
}
