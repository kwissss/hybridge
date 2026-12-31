use std::num::NonZeroU64;
use std::time::Instant;

use super::Press;
use super::commands::{Definition, Level};
use super::components::Parts;
use super::panel_view::PanelButton;
use super::setting::{KEYS, Key};
use super::{
    Action, Core, Mark, PanelResponse, Rank, Recommended, access_page, auto_ranks_page, bans_page,
    competitions, joining_page, link_members_page, members_page, motd_page, nicknames_page,
    panel_view, permissions_page, purge_page, role_sync_pages, settings_pages, topic_pages,
};

// A page of the panel: its name in control IDs, who can open it, its section on the page above
// it, how it draws, and what its own controls, its opening, and the panel's closing do.
pub(super) struct Page {
    pub(super) name: &'static str,
    pub(super) level: Level,
    // The mark before the page's title in its section and, on a topic page, in its heading.
    pub(super) mark: Mark,
    pub(super) summary: Option<Summary>,
    pub(super) blocks: Blocks,
    pub(super) opened: fn(&mut Core, &PageOpened) -> Vec<Action>,
    pub(super) control: fn(&mut Core, &PagePress) -> Answer,
    // Each page's hook runs when a panel closes, whichever page it shows.
    pub(super) closed: fn(&mut Core, NonZeroU64),
    // Where the Back button leads while the page shows something inside it, such as a member
    // card. None leads to the page above it.
    pub(super) back: fn(&Core, NonZeroU64) -> Option<Control>,
    // The page's own buttons after Back in the bottom row, such as Previous and Next.
    pub(super) buttons: fn(&Core, NonZeroU64) -> Vec<PanelButton>,
    // A command whose permission on the Permissions page opens the page too.
    pub(super) command: Option<&'static Definition>,
    // The page shows the member list or the guild's ranks, so its section greys out its button
    // while the bridge has no list and can't read one.
    pub(super) needs_member_list: bool,
}

impl Page {
    // A page without a section on the page above it, controls of its own, or hooks.
    pub(super) const fn new(name: &'static str, level: Level, mark: Mark, blocks: Blocks) -> Page {
        Page {
            name,
            level,
            mark,
            summary: None,
            blocks,
            opened: |_, _| Vec::new(),
            control: |_, _| Answer::Redraw(Vec::new()),
            closed: |_, _| {},
            back: |_, _| None,
            buttons: |_, _| Vec::new(),
            command: None,
            needs_member_list: false,
        }
    }
}

pub(super) enum Blocks {
    // A heading over the page's settings, which the setting table draws.
    Settings(&'static str),
    // A heading over a section for each page below it that the member can open.
    Topic(&'static str),
    Own(fn(&Core, NonZeroU64, Level) -> Parts<'_>),
}

// The page's section on the page above it: its text after the page mark, and the label of its
// button.
pub(super) struct Summary {
    pub(super) text: fn(&Core, Level) -> String,
    pub(super) button: &'static str,
}

pub(super) struct PageOpened {
    // The panel is open to all staff, so another member can have opened it.
    pub(super) by: NonZeroU64,
    pub(super) now: Instant,
}

// A press or a form on one of the page's own controls.
pub(super) struct PagePress<'a> {
    pub(super) panel: NonZeroU64,
    pub(super) action: &'a str,
    pub(super) press: &'a Press,
    pub(super) now: Instant,
}

macro_rules! pages {
    ($($area:ident in $parent:ident, $title:literal => $page:expr,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub enum Area {
            $($area,)*
        }

        pub(super) const AREAS: [Area; [$(Area::$area),*].len()] = [$(Area::$area),*];

        impl Area {
            pub(super) fn page(self) -> &'static Page {
                match self {
                    $(Area::$area => &$page,)*
                }
            }

            // The page that its Back button leads to, which shows its section or its button.
            pub(super) fn parent(self) -> Area {
                match self {
                    $(Area::$area => Area::$parent,)*
                }
            }

            // The page's name in its heading.
            fn title(self) -> &'static str {
                match self {
                    $(Area::$area => $title,)*
                }
            }
        }
    };
}

// Each page and the page above it, in the order of their sections. The overview is the first
// page, with no page above it.
pages! {
    Overview in Overview, "Hybridge settings" => panel_view::OVERVIEW,
    MembersTopic in Overview, "Members" => topic_pages::MEMBERS,
    ChatTopic in Overview, "Chat" => topic_pages::CHAT,
    Staff in Overview, "Staff" => topic_pages::STAFF,
    BridgeTopic in Overview, "Bridge" => topic_pages::BRIDGE,
    Members in MembersTopic, "Member list" => members_page::PAGE,
    LinkMembers in MembersTopic, "Link members" => link_members_page::PAGE,
    Joining in MembersTopic, "Joining" => joining_page::PAGE,
    Bans in MembersTopic, "Bans" => bans_page::PAGE,
    Purge in MembersTopic, "Purge" => purge_page::PAGE,
    AutoRanks in MembersTopic, "Automatic ranks" => auto_ranks_page::PAGE,
    Competitions in MembersTopic, "Competitions" => competitions::page::PAGE,
    Roles in MembersTopic, "Role sync" => role_sync_pages::ROLES,
    RankRoles in Roles, "Rank roles" => role_sync_pages::RANK_ROLES,
    Nicknames in Roles, "Nicknames" => nicknames_page::PAGE,
    Access in Staff, "Access" => access_page::PAGE,
    Permissions in Staff, "Permissions" => permissions_page::PAGE,
    Limits in Staff, "Limits" => settings_pages::LIMITS,
    Channels in ChatTopic, "Channels" => settings_pages::CHANNELS,
    Messages in ChatTopic, "Messages" => settings_pages::MESSAGES,
    Commands in ChatTopic, "Commands" => settings_pages::COMMANDS,
    Chips in ChatTopic, "Chips" => settings_pages::CHIPS,
    ChatLook in ChatTopic, "Chat look" => settings_pages::CHAT_LOOK,
    Notifications in ChatTopic, "Guild notifications" => settings_pages::NOTIFICATIONS,
    Motd in ChatTopic, "MOTD" => motd_page::PAGE,
    News in ChatTopic, "Hypixel news" => settings_pages::NEWS,
}

// Each page but the overview, by its name and its way from the overview, for /config's choices.
pub fn config_areas() -> impl Iterator<Item = (&'static str, String)> {
    AREAS
        .into_iter()
        .filter(|&area| area != Area::Overview)
        .map(|area| (area.page().name, area.path()))
}

impl Area {
    fn find(name: &str) -> Option<Area> {
        AREAS.into_iter().find(|area| area.page().name == name)
    }

    pub(super) fn from_name(name: &str) -> Area {
        Area::find(name).unwrap_or(Area::Overview)
    }

    // The way to the page from the overview, such as "Members › Role sync".
    pub(super) fn path(self) -> String {
        let mut titles = Vec::new();
        let mut area = self;
        while area != Area::Overview {
            titles.insert(0, area.title());
            area = area.parent();
        }
        titles.join(" › ")
    }

    // The settings that the page shows and resets.
    pub fn keys(self) -> Vec<Key> {
        KEYS.into_iter().filter(|key| key.page() == self).collect()
    }
}

// A control of a settings panel. Discord sends it back as cfg:{panel}:{verb}:{argument}.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Control {
    Area(Area),
    // Reset asks first, and only ConfirmReset changes the settings.
    Reset(Area),
    ConfirmReset(Area),
    CancelQuestion(Area),
    Form(Key),
    Text(Key),
    Set(Key),
    Toggle(Key),
    // A switch that cancels competitions asks first, and only ConfirmOff turns it off.
    ConfirmOff(Key),
    Rank(Rank),
    // Features of the page that lack a permission in the game try again, and the bridge reads its
    // permissions.
    CheckAgain(Area),
    // A control of a guild page, which the page reads, such as cfg:{panel}:motd:edit.
    Page(Area, String),
    // Log in on the setup checklist, which answers with the login link.
    Login,
    // A recommended item's button, which opens the page where it is set.
    Recommended(Recommended),
    // Move to another server asks first, and only ConfirmMove forgets the bridge's server.
    Move,
    ConfirmMove,
    CancelMove,
    // The run that lets anyone message the bridge account asks first, and only
    // ConfirmMessagePrivacy starts it.
    MessagePrivacy,
    ConfirmMessagePrivacy,
    CancelMessagePrivacy,
}

impl Control {
    pub(super) fn id(&self, panel: NonZeroU64) -> String {
        let (verb, argument) = match self {
            Control::Area(area) => ("area", area.page().name),
            Control::Reset(area) => ("reset", area.page().name),
            Control::ConfirmReset(area) => ("confirm_reset", area.page().name),
            Control::CancelQuestion(area) => ("cancel_question", area.page().name),
            Control::Form(key) => ("form", key.name()),
            Control::Text(key) => ("text", key.name()),
            Control::Set(key) => ("set", key.name()),
            Control::Toggle(key) => ("toggle", key.name()),
            Control::ConfirmOff(key) => ("confirm_off", key.name()),
            Control::Rank(rank) => ("rank", rank.as_str()),
            Control::CheckAgain(area) => ("check_again", area.page().name),
            Control::Page(area, argument) => (area.page().name, argument.as_str()),
            Control::Login => ("login", "account"),
            Control::Recommended(item) => ("recommended", item.name()),
            Control::Move => ("move", "server"),
            Control::ConfirmMove => ("confirm_move", "server"),
            Control::CancelMove => ("cancel_move", "server"),
            Control::MessagePrivacy => ("message_privacy", "account"),
            Control::ConfirmMessagePrivacy => ("confirm_message_privacy", "account"),
            Control::CancelMessagePrivacy => ("cancel_message_privacy", "account"),
        };
        format!("cfg:{panel}:{verb}:{argument}")
    }

    pub(super) fn parse(id: &str) -> Option<(NonZeroU64, Control)> {
        let (panel, rest) = id.strip_prefix("cfg:")?.split_once(':')?;
        let (verb, argument) = rest.split_once(':')?;
        let key = || Key::from_name(argument);
        let control = match verb {
            "area" => Control::Area(Area::from_name(argument)),
            "reset" => Control::Reset(Area::from_name(argument)),
            "confirm_reset" => Control::ConfirmReset(Area::from_name(argument)),
            "cancel_question" => Control::CancelQuestion(Area::from_name(argument)),
            "form" => Control::Form(key()?),
            "text" => Control::Text(key()?),
            "set" => Control::Set(key()?),
            "toggle" => Control::Toggle(key()?),
            "confirm_off" => Control::ConfirmOff(key()?),
            "rank" => Control::Rank(argument.into()),
            "check_again" => Control::CheckAgain(Area::find(argument)?),
            "login" => Control::Login,
            "recommended" => Control::Recommended(Recommended::from_name(argument)?),
            "move" => Control::Move,
            "confirm_move" => Control::ConfirmMove,
            "cancel_move" => Control::CancelMove,
            "message_privacy" => Control::MessagePrivacy,
            "confirm_message_privacy" => Control::ConfirmMessagePrivacy,
            "cancel_message_privacy" => Control::CancelMessagePrivacy,
            page => Control::Page(Area::find(page)?, argument.into()),
        };
        Some((panel.parse().ok()?, control))
    }

    // A page's own controls need the page's level, and a setting needs an admin.
    pub(super) fn level(&self) -> Level {
        match self {
            Control::Area(area) | Control::Page(area, _) | Control::CheckAgain(area) => {
                area.page().level
            }
            _ => Level::Admin,
        }
    }
}

// What a page's control answers.
pub(super) enum Answer {
    // The redrawn page, and these actions after it.
    Redraw(Vec<Action>),
    Form(PanelResponse),
    Refusal(String),
    // The control's own reply, such as a private one that waits for a lookup.
    Reply(Vec<Action>),
}
