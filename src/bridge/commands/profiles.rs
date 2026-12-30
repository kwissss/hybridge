use super::Definition;
use super::profile_lookups::lookup;
use crate::bridge::CommandAnswer;
use crate::bridge::answer_style::{plural, thousands};
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::player_api::ListedProfile;

pub const PROFILES: Definition = Definition {
    takes_profile: false,
    ..lookup(
        "profiles",
        &["profile"],
        "Profiles",
        "List a player's profiles with their SkyBlock levels",
        |core, invocation, now| {
            let lookup = Lookup::new(&PROFILES, |profile, _, _| Ok(profiles_answer(profile)));
            core.start_lookup(lookup, invocation, now)
        },
    )
};

fn entry(profile: &ListedProfile) -> String {
    let marks: Vec<&str> = (profile.selected.then_some("selected").into_iter())
        .chain(profile.mode)
        .collect();
    let entry = format!("{} {}", profile.name, bold(thousands(profile.level)));
    if marks.is_empty() {
        entry
    } else {
        format!("{entry} ({})", marks.join(", "))
    }
}

fn profiles_answer(profile: &MemberProfile) -> CommandAnswer {
    let player = bold(&profile.player);
    let entries: Vec<String> = profile.listed.iter().map(entry).collect();
    let count = plural(entries.len() as u64, "profile");
    let post = on_discord(&format!("{player} has {count}\n{}", entries.join("\n")));
    let line = format!("{player} has {}", entries.join(", "));
    CommandAnswer::in_game(line).posted_as(post)
}
