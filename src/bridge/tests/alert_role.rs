use super::account_leaves::LEFT;
use super::bans::{ban, steve};
use super::feature_permissions::channels;
use super::join_requests::JOINED;
use super::logout::admin_slash;
use super::members_page::{feed, list_of, listed};
use super::moderation::{press, submit};
use super::panel::{open, text};
use super::player_links::directory_knows;
use super::*;

const LINK: &str = "https://www.microsoft.com/link?otc=ABCD1234";
const PROMPT: &str = "**Microsoft login**\nOpen https://www.microsoft.com/link?otc=ABCD1234 in a private browser window, and log in with the bridge account, not your own.";
const ALERT_ROLE: NonZeroU64 = NonZeroU64::new(44).unwrap();
const MENTION: &str = "<@&44>";

fn with_role() -> Settings {
    settings().with_alert_role(Some(ALERT_ROLE))
}

fn prompt() -> Event {
    Event::LoginPrompt(LINK.into())
}

// The kind, the role, and the text sections of each alert.
fn alerts(actions: Vec<Action>) -> Vec<(AlertKind, Option<NonZeroU64>, Vec<String>)> {
    (actions.into_iter())
        .filter_map(|action| match action {
            Action::Alert {
                kind, role, card, ..
            } => Some((kind, role, card.sections)),
            _ => None,
        })
        .collect()
}

// The role that each prompt of the login pings.
fn pinged(core: &mut Core, now: Instant) -> Option<NonZeroU64> {
    let prompts = alerts(core.handle(prompt(), now));
    let [(AlertKind::LoginPrompt, role, sections)] = &prompts[..] else {
        panic!("{prompts:?}");
    };
    let mention = role.map(|_| MENTION.to_string());
    let expected: Vec<String> = [PROMPT.to_string()].into_iter().chain(mention).collect();
    assert_eq!(sections, &expected);
    *role
}

fn on(event: fn() -> Event) -> impl Fn(Settings) -> Vec<Action> {
    move |settings| {
        let (mut core, now) = settled_core_with(settings);
        core.handle(event(), now)
    }
}

fn key_refused() -> Event {
    let refusal = r#"{"success":false,"cause":"Invalid API key"}"#;
    fetched_with_limit(Fetch::Profiles(STEVE), 403, refusal, None)
}

fn full_disk() -> Result<(), String> {
    Err("database or disk is full".into())
}

fn banned() -> Event {
    Event::Closed("You are temporarily banned for 29d from this server!".into())
}

fn muted(settings: Settings) -> Vec<Action> {
    let (mut core, now) = settled_core_with(settings);
    core.handle(discord("Alice", "hi"), now);
    core.handle(line("Your mute will expire in 6d 23h 59m"), now)
}

// A banned player joins again after Hypixel refused to kick them.
fn banned_player_stays(settings: Settings) -> Vec<Action> {
    let kept = Kept {
        bans: vec![ban("griefing", None)],
        ..Kept::default()
    };
    let (mut core, now) = settled_core_with((settings.with_lookups(false), kept));
    core.handle(line(JOINED), now);
    core.handle(steve(), now);
    let refusal = "You do not have permission to kick people from the guild!";
    core.handle(line(refusal), now);
    core.handle(line(JOINED), now + Duration::from_secs(60))
}

fn made_guild_master(settings: Settings) -> Vec<Action> {
    let list = |master: &str, member: &str| {
        list_of(vec![
            line("                             -- Guild Master --"),
            listed(&format!("{master} ●  "), &[true]),
            line("                             -- Member --"),
            listed(&format!("{member} ●  "), &[true]),
        ])
    };
    let (account, steve) = ("[VIP+] TIDEWATERRRRRRRR", "[MVP+] Steve");
    let kept = Kept {
        player_names: directory_knows(&["Steve"]),
        ..Kept::default()
    };
    let (mut core, now) = ready_core_with((settings, kept));
    feed(&mut core, list(steve, account), now);
    all_permissions(&mut core, now);
    let now = guild_info_answered(&mut core, now);
    let transfer = "[MVP+] Steve transferred Guild Master rank to [VIP+] TIDEWATERRRRRRRR";
    core.handle(line(transfer), now);
    feed(&mut core, list(account, steve), now)
}

#[test]
fn an_alert_that_needs_a_person_pings_the_alert_role_and_names_it() {
    type Alerts = Box<dyn Fn(Settings) -> Vec<Action>>;
    let cases: [(AlertKind, Alerts); 9] = [
        (AlertKind::LoginPrompt, Box::new(on(prompt))),
        (AlertKind::ReconnectsStopped, Box::new(on(banned))),
        (AlertKind::ApiKeyRefused, Box::new(on(key_refused))),
        (
            AlertKind::DatabaseFailing,
            Box::new(on(|| Event::Written(full_disk()))),
        ),
        (
            AlertKind::BackupFailed,
            Box::new(on(|| Event::BackedUp(full_disk()))),
        ),
        (AlertKind::Muted, Box::new(muted)),
        (AlertKind::OutsideGuild, Box::new(on(|| line(LEFT)))),
        (
            AlertKind::BannedJoinNotKicked,
            Box::new(banned_player_stays),
        ),
        (AlertKind::GuildMaster, Box::new(made_guild_master)),
    ];
    for (kind, alerts_with) in cases {
        let without = alerts(alerts_with(settings()));
        assert!(without.iter().any(|(shown, ..)| *shown == kind), "{kind:?}");
        assert!(
            without.iter().all(|(_, role, _)| role.is_none()),
            "{without:?}"
        );
        // The other alerts of the same event stay as they are.
        let expected: Vec<_> = (without.into_iter())
            .map(|(shown, _, mut sections)| {
                let role = (shown == kind).then(|| {
                    match sections.last_mut() {
                        Some(small) if small.starts_with("-# ") => {
                            small.push_str(&format!("\n{MENTION}"));
                        }
                        _ => sections.push(MENTION.into()),
                    }
                    ALERT_ROLE
                });
                (shown, role, sections)
            })
            .collect();
        assert_eq!(alerts(alerts_with(with_role())), expected);
    }
}

#[test]
fn only_the_alerts_that_need_a_person_ping_the_alert_role() {
    let pinging: Vec<AlertKind> = (AlertKind::ALL.into_iter())
        .filter(|kind| kind.pings_role())
        .collect();
    assert_eq!(
        pinging,
        [
            AlertKind::ApiKeyRefused,
            AlertKind::BackupFailed,
            AlertKind::BannedJoinNotKicked,
            AlertKind::DatabaseFailing,
            AlertKind::GuildMaster,
            AlertKind::LoginPrompt,
            AlertKind::Muted,
            AlertKind::OutsideGuild,
            AlertKind::ReconnectsStopped,
        ]
    );
}

#[test]
fn only_the_first_login_prompt_pings_until_the_account_logs_in() {
    let mut core = core_from(with_role());
    let now = Instant::now();
    assert_eq!(pinged(&mut core, now), Some(ALERT_ROLE));
    core.handle(Event::LoginExpired, now);
    assert_eq!(pinged(&mut core, now), None);
    core.handle(
        Event::LoginFailed {
            problem: "The Minecraft login failed.".into(),
            saved_login: false,
        },
        now,
    );
    assert_eq!(pinged(&mut core, now), None);
    core.handle(account_login("Steve"), now);
    assert_eq!(pinged(&mut core, now), Some(ALERT_ROLE));
}

// The admin who ran /logout has the link in the reply.
#[test]
fn the_login_prompts_after_a_logout_ping_nobody_until_the_account_logs_in() {
    let (mut core, now) = ready_core_with(with_role());
    core.handle(account_login("Steve"), now);
    core.handle(admin_slash("logout", "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    let logged_out = core.handle(submit("Steve"), now);
    assert!(
        logged_out.contains(&Action::Logout(Logout::Account)),
        "{logged_out:?}"
    );
    assert_eq!(pinged(&mut core, now), None, "the prompt of the logout");
    core.handle(Event::LoginExpired, now);
    assert_eq!(pinged(&mut core, now), None, "the one after it");
    core.handle(account_login("Steve"), now);
    assert_eq!(pinged(&mut core, now), Some(ALERT_ROLE), "a new login");
}

#[test]
fn a_login_prompt_that_pinged_nobody_leaves_the_ping_to_the_next_one() {
    let deaf = channels(&[(LOG_CHANNEL.get(), false)]);
    let works = channels(&[(LOG_CHANNEL.get(), true)]);
    let (mut core, now) = ready_core_with(with_role());
    core.handle(deaf, now);
    assert_eq!(pinged(&mut core, now), None, "no working log channel");
    core.handle(works, now);
    assert_eq!(pinged(&mut core, now), Some(ALERT_ROLE));

    let (mut core, now) = ready_core();
    assert_eq!(pinged(&mut core, now), None, "no role");
    open(&mut core, now);
    let set = super::panel::panel_press("set:discord.alert_role", &["44"], "b1");
    core.handle(set, now);
    assert_eq!(pinged(&mut core, now), Some(ALERT_ROLE));
}

#[test]
fn an_alert_without_the_deleted_alert_role_still_posts_and_config_asks_for_a_new_one() {
    let (mut core, now) = ready_core_with(with_role());
    let deleted = "↳ ⚠️ **The alert role was deleted.** Pick a new one under Bridge.";
    let mut there = BotAccess {
        channels: [(LOG_CHANNEL, true)].into(),
        role_positions: [(ALERT_ROLE, 30), (SERVER, 0)].into(),
        ..BotAccess::default()
    };
    core.handle(bot_access(there.clone()), now);
    let shown = text(&open(&mut core, now));
    assert!(!shown.contains("alert role"), "{shown}");
    there.role_positions.remove(&ALERT_ROLE);
    core.handle(bot_access(there), now);
    let shown = text(&open(&mut core, now));
    assert!(shown.contains(deleted), "{shown}");
    assert_eq!(pinged(&mut core, now), None);
}

// A chat post has only members to ping, and Discord pings nobody whom a post doesn't list.
#[test]
fn a_mention_of_the_alert_role_in_guild_chat_pings_nobody_and_a_linked_member_still_gets_a_ping() {
    let kept = Kept {
        links: vec![super::player_links::link(7, "Steve")],
        player_names: directory_knows(&["Steve", "Bob"]),
        ..Kept::default()
    };
    let (mut core, now) = ready_core_with((with_role(), kept));
    let rows = vec![
        line("                             -- Member --"),
        listed("Steve ●  ", &[true]),
        listed("Bob ●  ", &[true]),
    ];
    feed(&mut core, list_of(rows), now);
    let said = core.handle(line("Guild > Bob: <@&44> and @Steve"), now);
    let pings: Vec<_> = (said.iter())
        .filter_map(|action| match action {
            Action::PostChat(post)
            | Action::Post {
                post: Post::Chat(post),
                ..
            } => Some(post.pings.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(pings, [[NonZeroU64::new(7).unwrap()]], "{said:?}");
}
