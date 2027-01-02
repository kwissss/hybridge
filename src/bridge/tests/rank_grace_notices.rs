use super::coleweight_ranks::member_elite_officer;
use super::offers::dm_ref;
use super::player_links::link;
use super::rank_graces::Read::*;
use super::rank_graces::{Guild, Read, carl_at, demoting};
use super::*;

pub(super) const STEVES: u64 = 3;
pub(super) const CARLS: u64 = 4;

pub(super) fn linked(links: &[(u64, &str)]) -> Guild {
    let (settings, kept) = demoting(member_elite_officer());
    let links = links.iter().map(|&(id, name)| link(id, name)).collect();
    Guild::with((settings, Kept { links, ..kept }), "Officer", "Elite")
}

// The DMs, with the tag, the member, and the text of each.
pub(super) fn dms(actions: &[Action]) -> Vec<(PostTag, u64, &str)> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Post {
                tag,
                post: Post::Dm { member, card },
            } => Some((*tag, member.get(), card.sections[0].as_str())),
            _ => None,
        })
        .collect()
}

fn texts(actions: &[Action]) -> Vec<(u64, &str)> {
    let dms = dms(actions).into_iter();
    dms.map(|(_, member, text)| (member, text)).collect()
}

// The cards for the officers.
pub(super) fn notices(actions: &[Action]) -> Vec<&str> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::PostCard { channel, card } if *channel == OFFICER_CHANNEL => {
                Some(card.sections[0].as_str())
            }
            _ => None,
        })
        .collect()
}

const NONE: [&str; 0] = [];

// Discord answers each DM of the actions, and the next tick follows.
fn answer_dms(guild: &mut Guild, actions: &[Action], message: Option<MessageRef>) -> Vec<Action> {
    let mut all = Vec::new();
    for (tag, _, _) in dms(actions) {
        all.extend(guild.core.handle(Event::Posted { tag, message }, guild.now));
    }
    all.extend(guild.core.handle(Event::Tick, guild.now));
    all
}

pub(super) const BOTH: [(PlayerUuid, Read); 2] = [(CARL, Place(5_431)), (STEVE, Hidden)];

#[test]
fn each_warned_member_gets_a_dm_and_the_officers_get_one_notice() {
    let mut guild = linked(&[(STEVES, "Steve"), (CARLS, "Carl")]);
    let ran = guild.run(0, &BOTH);
    assert_eq!(
        texts(&ran),
        [
            (
                CARLS,
                "**Your guild rank Elite**\n\
                 Elite asks for a Coleweight place in the top 5,000, and yours is 5,431. \
                 Get back into the top 5,000 by <t:1700604802:f>, or you lose the rank."
            ),
            (
                STEVES,
                "**Your guild rank Officer**\n\
                 Officer asks for a Coleweight place in the top 100, and your SkyBlock API \
                 is hidden, so nobody can see your place. Turn the API on by <t:1700604802:f>, or \
                 you lose the rank."
            ),
        ]
    );
    // The notice waits for the DMs, because it names the members who got none.
    assert_eq!(notices(&ran), NONE);
    let answered = answer_dms(&mut guild, &ran, Some(dm_ref()));
    assert_eq!(
        notices(&answered),
        ["**Automatic ranks**\n\
          These members have a week to meet the Coleweight place of their rank again:\n\
          Carl (Elite), Steve (Officer, SkyBlock API hidden)"]
    );
    assert_eq!(notices(&guild.core.handle(Event::Tick, guild.now)), NONE);
    // A period that goes on brings no other warning.
    let next = guild.run(1, &BOTH);
    assert_eq!((texts(&next), notices(&next)), (vec![], vec![]));
}

#[test]
fn the_notice_names_the_members_without_a_link_and_those_whose_dm_failed() {
    let mut guild = linked(&[(CARLS, "Carl")]);
    let ran = guild.run(0, &BOTH);
    let failed = answer_dms(&mut guild, &ran, None);
    assert_eq!(
        notices(&failed),
        ["**Automatic ranks**\n\
          These members have a week to meet the Coleweight place of their rank again:\n\
          Carl (Elite), Steve (Officer, SkyBlock API hidden)\n\
          Hybridge couldn't send these members a DM:\n\
          Carl, Steve"]
    );
}

#[test]
fn a_demoted_member_gets_a_dm_once_hypixel_confirms_it_and_the_officers_a_notice() {
    let mut guild = linked(&[(CARLS, "Carl")]);
    guild.run(0, &carl_at(Place(5_431)));
    let ran = guild.run(7, &carl_at(Place(5_431)));
    assert_eq!((texts(&ran), notices(&ran)), (vec![], vec![]));
    let confirmed = guild.line("[MVP] Carl was demoted from Elite to Member");
    assert_eq!(
        texts(&confirmed),
        [(
            CARLS,
            "**Your guild rank Member**\n\
             You moved from Elite to Member. Elite asks for a Coleweight place in the top \
             5,000, and yours is 5,431."
        )]
    );
    let answered = answer_dms(&mut guild, &confirmed, Some(dm_ref()));
    assert_eq!(
        notices(&answered),
        ["**Automatic ranks**\n\
          These members lost the Coleweight place of their rank and moved down:\n\
          Carl (Elite → Member)"]
    );
    let said = |action: &&Action| matches!(action, Action::SendInGame(line) if line.starts_with("gc ") || line.starts_with("oc "));
    let all = [ran, confirmed, answered];
    assert_eq!(all.iter().flatten().filter(said).count(), 0);
}

#[test]
fn a_demotion_for_a_hidden_api_says_so_in_the_dm() {
    let mut guild = linked(&[(CARLS, "Carl")]);
    guild.run(0, &carl_at(Hidden));
    guild.run(7, &carl_at(Hidden));
    let confirmed = guild.line("[MVP] Carl was demoted from Elite to Member");
    assert_eq!(
        texts(&confirmed),
        [(
            CARLS,
            "**Your guild rank Member**\n\
             You moved from Elite to Member. Elite asks for a Coleweight place in the top \
             5,000, and your SkyBlock API is hidden, so nobody can see your place."
        )]
    );
}

// A run can warn some members and demote others, and Hypixel answers each demotion on its own.
#[test]
fn the_warnings_and_the_demotions_of_a_run_come_in_one_notice() {
    let mut guild = linked(&[]);
    guild.run(0, &carl_at(Place(5_431)));
    let ran = guild.run(7, &BOTH);
    assert_eq!(notices(&ran), NONE);
    let confirmed = guild.line("[MVP] Carl was demoted from Elite to Member");
    assert_eq!(
        notices(&confirmed),
        ["**Automatic ranks**\n\
          These members have a week to meet the Coleweight place of their rank again:\n\
          Steve (Officer, SkyBlock API hidden)\n\
          These members lost the Coleweight place of their rank and moved down:\n\
          Carl (Elite → Member)\n\
          Hybridge couldn't send these members a DM:\n\
          Carl, Steve"]
    );
}

#[test]
fn the_notice_waits_5_minutes_for_a_dm_at_most_and_a_stop_sends_it_at_once() {
    let ran = |guild: &mut Guild| {
        let ran = guild.run(0, &carl_at(Place(5_431)));
        assert_eq!(notices(&ran), NONE);
    };
    let notice = ["**Automatic ranks**\n\
          These members have a week to meet the Coleweight place of their rank again:\n\
          Carl (Elite)"];
    let mut guild = linked(&[(CARLS, "Carl")]);
    ran(&mut guild);
    let early = guild.now + Duration::from_secs(290);
    assert_eq!(notices(&guild.core.handle(Event::Tick, early)), NONE);
    let due = guild.now + Duration::from_secs(300);
    assert_eq!(notices(&guild.core.handle(Event::Tick, due)), notice);

    let mut guild = linked(&[(CARLS, "Carl")]);
    ran(&mut guild);
    let stop = Event::ShuttingDown(StopReason::Sigterm);
    assert_eq!(notices(&guild.core.handle(stop, guild.now)), notice);
}
