use super::*;

// The bridge account's own line in guild chat, which shows that it is in a guild.
pub(super) const ONLINE_LINE_BACK: &str = "Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Bridge is online.";

// Shaped like a join notification captured on 2026-12-19, with the bridge account as the
// player.
pub(super) const ACCOUNT_JOINED: &str = "[VIP+] TIDEWATERRRRRRRR joined the guild!";

pub(super) const MC_GREEN: u32 = 0x55FF55;

pub(super) const MC_GOLD: u32 = 0xFFAA00;

pub(super) const MC_WHITE: u32 = 0xFFFFFF;

pub(super) const MC_RED: u32 = 0xFF5555;

pub(super) const MC_DARK_RED: u32 = 0xAA0000;

// Captured on 2026-12-19, with a made-up guild name: what Hypixel shows the joiner, raw
// `§aYou joined §6MyGuild§a!`.
pub(super) fn you_joined() -> Event {
    Event::ChatLine(ChatText {
        text: "You joined MyGuild!".into(),
        colors: vec![(0, MC_GREEN), (11, MC_GOLD), (18, MC_GREEN)],
        sender: None,
    })
}

// captured 2026-12-19: the bridge account's answer as the Guild Master of the test guild.
pub(super) const GUILD_MASTER: [&str; 18] = [
    "-----------------------------------------------------",
    "                      Guild Master Rank Permissions",
    " - Audit Log",
    " - Change Guild Discord",
    " - Change ranks",
    " - Guild Finder options",
    " - Guild Party",
    " - Guild Settings",
    " - Invite members",
    " - Kick Members",
    " - Modify Guild MOTD",
    " - Modify Guild Name",
    " - Modify Guild Tag",
    " - Mute Members",
    " - Officer Chat",
    " - View Stats",
    "",
    "-----------------------------------------------------",
];

// Hypixel answers the read of the bridge account's permissions with every permission, as for
// the Guild Master.
pub(super) fn all_permissions(core: &mut Core, now: Instant) {
    for text in GUILD_MASTER {
        core.handle(line(text), now);
    }
}

// The same answer in one packet, as Hypixel sends a framed answer at times.
pub(super) fn all_permissions_packet() -> Event {
    line(&GUILD_MASTER.join("\n"))
}

// Captured from the bridge account's /g online in the test guild.
pub(super) const ONLINE_LIST: [&str; 10] = [
    "-----------------------------------------------------",
    "Guild Name: Quiet Harbor Lanterns",
    "",
    "                             -- Guild Master --",
    "[VIP+] TIDEWATERRRRRRRR ●  ",
    "",
    "Total Members: 1",
    "Online Members: 1",
    "Offline Members: 0",
    "-----------------------------------------------------",
];

pub(super) fn feed_online_list(core: &mut Core, now: Instant) -> Vec<Action> {
    ONLINE_LIST
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect()
}

// Hypixel's refusals of a line, as captured.
pub(super) const REPEAT: &str = "You cannot say the same message twice!";
pub(super) const TOO_FAST: &str = "You are sending commands too fast! Please slow down.";
pub(super) const TOO_MANY: &str =
    "You are sending too many commands! Please try again in a few seconds.";
pub(super) const SPAM: &str = "Blocked excessive spam!";

pub(super) const REJECTIONS: [&str; 7] = [
    REPEAT,
    "Advertising is against the rules. You will receive a punishment on the server if you attempt to advertise.",
    "We blocked your comment \"hi\" because it is not allowed!",
    "You don't have access to the officer chat!",
    "Your mute will expire in 6d 23h 59m",
    "You're currently guild muted for 59m 59s!",
    "You must be in a guild to use this command!",
];
