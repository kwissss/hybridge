pub(super) mod accept;
mod accessory_power;
mod approval_cards;
pub(super) mod approvals;
mod auctions;
mod back;
mod balance;
mod baltop;
pub(super) mod ban;
mod bazaar;
pub(super) mod bestiary;
pub(super) mod bestiary_kills;
mod bet;
pub(super) mod bingo;
mod boo;
pub(super) mod boop;
mod calc;
mod calc_sum;
pub(super) mod catacombs;
mod chips;
mod chocolate;
mod coinflip;
pub(super) mod coleweight;
mod coleweight_top;
pub(super) mod collection;
pub(super) mod commissions;
mod competition;
pub(super) mod confirmations;
mod corpses;
mod daily;
mod damage;
mod deaths;
mod definition;
pub(super) mod demote;
mod diana;
mod dice;
mod dice_stats;
mod dice_text;
mod dice_top;
mod dojo;
mod dragons;
mod eight_ball;
pub(super) mod essence;
mod events;
mod experience_days;
mod faction;
mod fairy_souls;
mod fetchur;
pub(super) mod fire_sale;
mod fishing;
pub(super) mod floor;
pub(super) mod force_link;
pub(super) mod forge;
mod forge_recipes;
mod fossils;
pub(super) mod fun;
pub(super) mod garden;
mod gifts;
mod grouped_names;
pub(super) mod guild;
pub(super) mod guild_by_name;
pub(super) mod guild_experience;
mod guild_info;
pub(super) mod guild_of;
pub(super) mod help;
mod history;
mod hotf;
mod hotm;
pub(super) mod inactivity;
pub(super) mod invitation;
pub(super) mod invite;
mod jacob;
mod join;
pub(super) mod kick;
mod kills;
pub(super) mod kuudra;
mod last_run;
mod leave;
pub(super) mod level;
pub(super) mod link;
pub(super) mod list;
mod log;
pub(super) mod logout;
pub(super) mod mayor;
mod member;
mod minions;
mod mob_kills;
pub(super) mod moderation;
pub(super) mod museum;
pub(super) mod mute;
pub(super) mod networth;
mod next_mayor;
pub(super) mod next_rank;
mod next_rank_text;
pub(super) mod nucleus;
pub(super) mod online;
mod ores;
mod pay;
mod personal_best;
mod pet;
pub(super) mod pet_levels;
mod pick;
pub(super) mod player_commands;
mod powder;
pub(super) mod prices;
mod profile_line;
mod profile_lookups;
mod profiles;
pub(super) mod promote;
pub(super) mod purse;
mod queries;
mod quest;
pub(super) mod raw;
mod reconnect;
pub(super) mod replies;
pub(super) mod requirements;
mod rift;
pub(super) mod run;
pub(super) mod sack;
mod safari;
mod scatha;
pub(super) mod seen;
pub(super) mod set_rank;
mod shards;
pub(super) mod skills;
pub(super) mod skyblock;
pub(super) mod slayer;
mod slots;
mod slow;
mod status;
mod timed_list;
mod top;
mod top_today;
mod top_week;
mod traps;
mod trees;
pub(super) mod trophy_fish;
pub(super) mod unban;
pub(super) mod unlink;
pub(super) mod unmute;
mod weather;
mod weather_islands;

use std::num::NonZeroU64;

use super::cards::RED;
pub use super::directory::valid_player_name;
use super::{CONFIG, Card};
pub(super) use definition::CORRECTION_COOLDOWN;
pub use definition::{
    Argument, Category, Definition, GameHelp, Invocation, Kind, Level, ModerationCommand, Query,
    Run, Switch,
};
use definition::{
    GUILD_MEMBER, MEMBER_OR_UUID, OPTIONAL_PLAYER, OPTIONAL_PLAYER_OR_MENTION, PLAYER,
    PLAYER_OR_EVERYONE, PLAYER_OR_MENTION,
};

// Every command but /raw, in the order in which help shows them.
const COMMANDS: &[Definition] = &[
    level::LEVEL,
    profile_line::PROFILE_LINE,
    profiles::PROFILES,
    skills::SKILLS,
    catacombs::CATACOMBS,
    slayer::SLAYER,
    bestiary::BESTIARY,
    floor::FLOOR,
    personal_best::PERSONAL_BEST,
    kuudra::KUUDRA,
    last_run::LAST_RUN,
    trophy_fish::TROPHY_FISH,
    essence::ESSENCE,
    purse::PURSE,
    networth::NETWORTH,
    museum::MUSEUM,
    collection::COLLECTION,
    sack::SACK,
    deaths::DEATHS,
    kills::KILLS,
    damage::DAMAGE,
    accessory_power::ACCESSORY_POWER,
    diana::DIANA,
    dragons::DRAGONS,
    gifts::GIFTS,
    chocolate::CHOCOLATE,
    pet::PET,
    dojo::DOJO,
    faction::FACTION,
    rift::RIFT,
    fishing::FISHING,
    minions::MINIONS,
    garden::GARDEN,
    jacob::JACOB,
    safari::SAFARI,
    shards::SHARDS,
    traps::TRAPS,
    powder::POWDER,
    hotm::HOTM,
    nucleus::NUCLEUS,
    scatha::SCATHA,
    corpses::CORPSES,
    commissions::COMMISSIONS,
    ores::ORES,
    fossils::FOSSILS,
    hotf::HOTF,
    trees::TREES,
    forge::FORGE,
    fetchur::FETCHUR,
    fairy_souls::FAIRY_SOULS,
    coleweight::COLEWEIGHT,
    coleweight_top::COLEWEIGHT_TOP,
    competition::COMPETITION,
    online::ONLINE,
    seen::SEEN,
    guild_of::GUILD_OF,
    guild_by_name::GUILD_BY_NAME,
    list::LIST,
    guild_experience::GUILD_EXPERIENCE,
    next_rank::NEXT_RANK,
    requirements::REQUIREMENTS,
    mayor::MAYOR,
    next_mayor::NEXT_MAYOR,
    events::EVENTS,
    bingo::BINGO,
    fire_sale::FIRE_SALE,
    weather::WEATHER,
    boop::BOOP,
    boo::BOO,
    eight_ball::EIGHT_BALL,
    coinflip::COINFLIP,
    dice::DICE,
    pick::PICK,
    dice_stats::DICE_STATS,
    dice_top::DICE_TOP,
    calc::CALC,
    balance::BALANCE,
    daily::DAILY,
    baltop::BALTOP,
    pay::PAY,
    bet::BET,
    slots::SLOTS,
    status::STATUS,
    help::HELP,
    reconnect::RECONNECT,
    logout::LOGOUT,
    mute::MUTE,
    unmute::UNMUTE,
    invite::INVITE,
    kick::KICK,
    promote::PROMOTE,
    demote::DEMOTE,
    set_rank::SETRANK,
    accept::ACCEPT,
    leave::LEAVE,
    join::JOIN,
    slow::SLOW,
    guild_info::GUILD_INFO,
    quest::QUEST,
    top::TOP,
    member::MEMBER,
    history::HISTORY,
    log::LOG,
    link::LINK,
    unlink::UNLINK,
    force_link::FORCELINK,
    inactivity::INACTIVITY,
    back::BACK,
    ban::BAN,
    unban::UNBAN,
    bazaar::BAZAAR,
    auctions::AUCTIONS,
];

pub fn all() -> impl Iterator<Item = &'static Definition> {
    COMMANDS.iter()
}

// A form of the command that works, for an example in a hint. The slash form works in every channel,
// and the prefix only in the bridge channels.
pub fn example(definition: &Definition, prefix: &str) -> String {
    if has_slash(definition) {
        return format!("/{}", definition.name);
    }
    let name = (definition.prefix_names.iter().copied().flatten()).next();
    format!(
        "{prefix}{}",
        name.map_or(definition.name.into(), |name| name.to_lowercase())
    )
}

pub fn has_slash(definition: &Definition) -> bool {
    !matches!(definition.run, Run::Chat(_))
}

// The slash commands, where only a debug setting turns on the raw ones.
pub fn slash(raw: bool) -> impl Iterator<Item = &'static Definition> {
    all()
        .filter(|definition| has_slash(definition))
        .chain(raw.then_some(&raw::RAW))
}

// The command as the member wrote it, for an audit entry.
pub fn written(definition: &Definition, arguments: &[String]) -> String {
    std::iter::once(format!("/{}", definition.name))
        .chain(arguments.iter().cloned())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn find(name: &str) -> Option<&'static Definition> {
    all().find(|definition| {
        std::iter::once(&definition.name)
            .chain(definition.aliases)
            .chain(definition.other_names)
            .any(|known| known.eq_ignore_ascii_case(name))
    })
}

// A name for a trace, which never holds what a member typed. It names also a command that the chat
// does not take.
pub fn fixed_name(name: &str) -> &'static str {
    let only_slash = || {
        [CONFIG, raw::RAW.name]
            .into_iter()
            .find(|known| known.eq_ignore_ascii_case(name))
    };
    (find(name).map(|definition| definition.name))
        .or_else(only_slash)
        .unwrap_or("unknown")
}

// The command that a name with the prefix runs, and the first argument if the name is one.
pub fn typed(name: &str) -> Option<(&'static Definition, Option<&'static str>)> {
    let argument = all().find_map(|definition| {
        (definition.prefix_names.iter().copied().flatten())
            .find(|known| known.eq_ignore_ascii_case(name))
            .map(|known| (definition, Some(*known)))
    });
    argument.or_else(|| {
        find(name)
            .filter(|definition| definition.prefix_names.is_empty())
            .map(|definition| (definition, None))
    })
}

// The core answers these itself, so they also work with the prefix in the game.
pub fn works_in_game(definition: &Definition) -> bool {
    definition.level == Level::Everyone
        && matches!(
            definition.run,
            Run::Answer(_) | Run::Chat(_) | Run::Private(_)
        )
}

pub fn starts_officer_action(definition: &Definition) -> bool {
    matches!(definition.run, Run::Guild(_) | Run::Officer(_))
}

pub fn officer_prefix(definition: &Definition) -> bool {
    matches!(&definition.run, Run::Guild(guild) if guild.prefix)
}

pub fn failure_card(title: &str, text: &str) -> Card {
    Card::titled(title, text, RED)
}

// The audit entry of an answer to the question about the guild.
pub fn audit_entry(
    title: &str,
    member: NonZeroU64,
    command: &str,
    reply: &str,
    color: u32,
) -> Card {
    let facts = [("By", format!("<@{member}>")), ("Command", command.into())];
    Card::entry(color, None, title, reply, &facts, "")
}
