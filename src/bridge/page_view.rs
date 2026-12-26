use super::auto_ranks_page::AutoRanksView;
use super::competitions::page::CompetitionsView;
use super::link_members_page::LinkMembersView;
use super::members_page::MembersView;
use super::motd_page::MotdView;
use super::nicknames_page::NicknamesView;
use super::panel_pages::Area;
use super::permissions_page::PermissionsView;
use super::purge_page::PurgeView;

// The view state of one page: the state that one open panel keeps while it shows the page.
pub(super) trait View: 'static {
    fn of(view: &PageView) -> Option<&Self>;
    fn of_mut(view: &mut PageView) -> Option<&mut Self>;
}

macro_rules! views {
    ($($area:ident => $view:ident,)*) => {
        // The view state of the page that an open panel shows, such as its page number, a search,
        // or a preview. Opening a page starts it fresh, and closing the panel drops it, so two
        // panels never share it.
        pub(super) enum PageView {
            $($area($view),)*
            // A page that keeps no view state.
            Stateless,
        }

        impl PageView {
            pub(super) fn fresh(area: Area) -> PageView {
                match area {
                    $(Area::$area => PageView::$area($view::default()),)*
                    _ => PageView::Stateless,
                }
            }
        }

        $(impl View for $view {
            fn of(view: &PageView) -> Option<&Self> {
                match view {
                    PageView::$area(view) => Some(view),
                    _ => None,
                }
            }

            fn of_mut(view: &mut PageView) -> Option<&mut Self> {
                match view {
                    PageView::$area(view) => Some(view),
                    _ => None,
                }
            }
        })*
    };
}

views! {
    Members => MembersView,
    LinkMembers => LinkMembersView,
    Motd => MotdView,
    Permissions => PermissionsView,
    Nicknames => NicknamesView,
    Purge => PurgeView,
    AutoRanks => AutoRanksView,
    Competitions => CompetitionsView,
}
