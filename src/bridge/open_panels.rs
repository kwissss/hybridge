use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::commands::Level;
use super::page_view::{PageView, View};
use super::panel_pages::{AREAS, Area, Control};
use super::panel_view::Panel;
use super::{Action, Change, Core, Interaction, PanelResponse};

// A panel without use for this long closes, before Discord's 15-minute interaction token
// expires.
const IDLE: Duration = Duration::from_secs(600);
const HISTORY: usize = 5;
// A page whose readout moves with each chat line, such as Members, would otherwise queue an edit
// for each line. Each edit replaces the one before, and the queue also carries the answers to
// presses, so the edits in between merge into one.
const EDIT_GAP: Duration = Duration::from_secs(2);

pub(super) struct OpenPanel {
    // The latest interaction, whose token can still edit the panel when it closes.
    pub(super) interaction: Interaction,
    pub(super) used: Instant,
    pub(super) area: Area,
    // The level of the member who opened it, which decides the pages that it shows.
    pub(super) level: Level,
    // The roles of the member at the last press, for a page that a command permission opens.
    pub(super) roles: Vec<NonZeroU64>,
    pub(super) changes: Vec<String>,
    // The pressed control that the page asks about first: Reset to defaults, Move to another
    // server, the run of Private Message Privacy, or a switch that cancels competitions.
    pub(super) asks: Option<Control>,
    // The view state of the page that the panel shows.
    pub(super) view: PageView,
    // The view that the member sees, from the last answer or edit.
    pub(super) shown: Panel,
    // The last edit, which an answer to a press does not count as.
    pub(super) edited: Option<Instant>,
}

impl OpenPanel {
    pub(super) fn show(&mut self, area: Area) {
        self.area = area;
        self.view = PageView::fresh(area);
    }
}

#[derive(Default)]
pub struct Panels {
    pub(super) open: HashMap<NonZeroU64, OpenPanel>,
    // Newest first.
    pub(super) history: Vec<Change>,
}

impl Panels {
    pub fn new(mut history: Vec<Change>) -> Self {
        history.truncate(HISTORY);
        Self {
            history,
            ..Self::default()
        }
    }

    pub(super) fn asks(&self, panel: NonZeroU64) -> Option<&Control> {
        self.open.get(&panel)?.asks.as_ref()
    }

    pub(super) fn end_question(&mut self, panel: NonZeroU64) {
        if let Some(open) = self.open.get_mut(&panel) {
            open.asks = None;
        }
    }

    // The view state of the page, while the panel shows it.
    pub(super) fn view<V: View>(&self, panel: NonZeroU64) -> Option<&V> {
        V::of(&self.open.get(&panel)?.view)
    }

    pub(super) fn view_mut<V: View>(&mut self, panel: NonZeroU64) -> Option<&mut V> {
        V::of_mut(&mut self.open.get_mut(&panel)?.view)
    }

    // The view state of the page in each panel that shows it.
    pub(super) fn views<V: View>(&self) -> impl Iterator<Item = &V> {
        self.open.values().filter_map(|open| V::of(&open.view))
    }

    pub(super) fn views_mut<V: View>(&mut self) -> impl Iterator<Item = &mut V> {
        self.open
            .values_mut()
            .filter_map(|open| V::of_mut(&mut open.view))
    }

    // A change made on the panel, with its line for the closed panel's summary.
    pub(super) fn record(&mut self, panel: NonZeroU64, summary: String, change: Change) {
        if let Some(open) = self.open.get_mut(&panel) {
            open.changes.push(summary);
        }
        self.history.insert(0, change);
        self.history.truncate(HISTORY);
    }
}

impl Core {
    pub(super) fn close_idle_panels(&mut self, now: Instant) -> Vec<Action> {
        self.close_panels(|open| now.duration_since(open.used) >= IDLE)
    }

    pub(super) fn close_all_panels(&mut self) -> Vec<Action> {
        self.close_panels(|_| true)
    }

    // The panel closes with its answer to this interaction.
    pub(super) fn close_panel(&mut self, panel: NonZeroU64, interaction: Interaction) -> Action {
        for area in AREAS {
            (area.page().closed)(self, panel);
        }
        let open = self.panels.open.remove(&panel);
        let changes = open.map(|open| open.changes).unwrap_or_default();
        Action::PanelRespond {
            interaction,
            response: PanelResponse::Update(super::panel_view::closed(&changes)),
        }
    }

    fn close_panels(&mut self, closes: impl Fn(&OpenPanel) -> bool) -> Vec<Action> {
        let closing: Vec<NonZeroU64> = self
            .panels
            .open
            .iter()
            .filter(|(_, open)| closes(open))
            .map(|(&id, _)| id)
            .collect();
        closing
            .into_iter()
            .filter_map(|id| {
                for area in AREAS {
                    (area.page().closed)(self, id);
                }
                self.panels.open.remove(&id)
            })
            .map(|open| Action::EditPanel {
                interaction: open.interaction,
                panel: super::panel_view::closed(&open.changes),
            })
            .collect()
    }

    // A page's view depends only on the core's state, so a panel whose view changed shows news,
    // such as a checked API key, without a pressed.
    pub(super) fn redraw_changed_panels(&mut self, now: Instant) -> Vec<Action> {
        let due: Vec<(NonZeroU64, Panel)> = self
            .panels
            .open
            .iter()
            .filter(|(_, open)| open.edited.is_none_or(|at| now - at >= EDIT_GAP))
            .map(|(&id, open)| (id, self.panel_view(id, open.area, open.level)))
            .collect();
        let mut actions = Vec::new();
        for (id, panel) in due {
            let Some(open) = self.panels.open.get_mut(&id) else {
                continue;
            };
            if open.shown != panel {
                open.shown = panel.clone();
                open.edited = Some(now);
                actions.push(Action::EditPanel {
                    interaction: open.interaction.clone(),
                    panel,
                });
            }
        }
        actions
    }
}
