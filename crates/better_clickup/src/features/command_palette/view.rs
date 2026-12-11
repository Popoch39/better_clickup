//! The view of the Command palette: a scrim and a panel laid over the shell while it is open,
//! with the field of the query, the results and a footer. A view of its own, cached by the
//! shell: typing, the caret and the highlight draw the palette again, and reuse the navigation,
//! the columns and the drawer under it as they were drawn.

use gpui_kit::base::Presence;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, Div, Entity, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle, Stateful,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Subscription, WeakEntity,
    WeakFocusHandle, Window, div, px, rgb,
};

use super::field_row::field_row;
use super::footer::footer;
use super::keys::{Confirm, Dismiss, HighlightNext, HighlightPrevious, KEY_CONTEXT, Toggle};
use super::results_list::{no_results, results_list, show_from_the_top, show_highlighted};
use super::search::{Catalog, SearchResult};
use super::shown_results::ShownResults;
use super::task_indexer::TaskIndexer;
use crate::session::{Overview, Session, SessionState, SidebarRow, SpaceContentState};
use crate::theme::metrics::{RADIUS_DRAWER, overlay_shadow};
use crate::theme::motion::{self, OVERLAY, QUICK};
use crate::theme::palette::{BORDER, BORDER_SOFT, INK, SURFACE};

const PANEL_WIDTH: f32 = 640.;
/// How far under the top of the window the panel sits.
const PANEL_TOP: f32 = 104.;
/// The space kept between the panel and the sides of a narrow window.
const WINDOW_MARGIN: f32 = 16.;
/// How far above its place the panel starts as it comes in, and ends as it leaves.
const DROP: f32 = 8.;
/// How much the scrim darkens what the window shows.
const SCRIM_OPACITY: f32 = 0.3;
const PLACEHOLDER: &str = "Search Tasks, Lists, Folders and Spaces";

pub struct CommandPalette {
    session: Entity<Session>,
    /// The Tasks of the Workspace shown, which load from the moment it is shown, whether the
    /// palette is open or not.
    task_indexer: Entity<TaskIndexer>,
    /// The field the query is typed in.
    query_input: Entity<InputState>,
    is_open: bool,
    /// What the open palette searches, gathered from the Session.
    catalog: Catalog,
    shown: ShownResults,
    /// The scroll of the results, which follows the highlight as the arrow keys move it.
    results_scroll: ScrollHandle,
    /// What had the focus when the palette opened, which gets it back when the palette closes
    /// without a choice.
    focus_before: Option<WeakFocusHandle>,
    _subscriptions: [Subscription; 3],
}

impl CommandPalette {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query_input = cx.new(|cx| InputState::new(window, cx).placeholder(PLACEHOLDER));
        let query_changed = cx.subscribe(&query_input, |palette, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                palette.search(cx);
            }
        });
        // A cached view draws again only once it is notified: reading the Session is not enough.
        let session_changed = cx.observe_in(&session, window, Self::session_changed);
        let task_indexer = cx.new(|cx| TaskIndexer::new(session.clone(), cx));
        let tasks_changed = cx.observe(&task_indexer, Self::tasks_changed);
        toggle_on_action(cx.weak_entity(), window.window_handle(), cx);
        Self {
            session,
            task_indexer,
            query_input,
            is_open: false,
            catalog: Catalog::default(),
            shown: ShownResults::default(),
            results_scroll: ScrollHandle::new(),
            focus_before: None,
            _subscriptions: [query_changed, session_changed, tasks_changed],
        }
    }

    /// Where the palette lies: over the whole shell. A cached view is laid out from this
    /// style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
    }

    /// Opens the palette, or closes it without a choice when it is open.
    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_open {
            self.dismiss(window, cx);
        } else {
            self.open(window, cx);
        }
    }

    /// Opens the palette on an empty field that takes the focus. Nothing happens without a
    /// Session, nor while a card is dragged: the drag ends first.
    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !is_signed_in(self.session.read(cx)) || cx.has_active_drag() {
            return;
        }
        self.gather_catalog(cx);
        // What changed in the Workspace since the last pass comes in while the palette is open.
        self.task_indexer
            .update(cx, |indexer, cx| indexer.catch_up(cx));
        self.shown = ShownResults::default();
        self.focus_before = window.focused(cx).map(|focused| focused.downgrade());
        self.query_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        // Before anything is typed: the items opened most recently.
        self.search(cx);
        self.is_open = true;
        cx.notify();
    }

    /// Drops the Task `task_id` from the Tasks to find: it turned out to be no longer in its
    /// List.
    pub fn drop_gone_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        self.task_indexer
            .update(cx, |indexer, cx| indexer.drop_gone_task(task_id, cx));
    }

    /// Closes the palette without a choice: what had the focus gets it back.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus_before = self.focus_before.take().and_then(|focus| focus.upgrade());
        self.close(cx);
        match focus_before {
            Some(focus) => window.focus(&focus, cx),
            None => window.blur(cx),
        }
    }

    /// Goes to the highlighted result, and closes the palette.
    fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(result) = self.shown.highlighted().cloned() else {
            return;
        };
        self.close(cx);
        // The choice may replace the view that had the focus: it is not given back.
        self.focus_before = None;
        window.blur(cx);
        self.session.update(cx, |session, cx| match result {
            SearchResult::Task(task) => session.open_task(task.list, &task.id, cx),
            SearchResult::List(list) => session.select_list(list, cx),
            // A Folder and a Space have no page of their own: the sidebar shows where they are.
            SearchResult::Folder(folder) => session.reveal(folder.row(), cx),
            SearchResult::Space(found) => {
                let space_id = found.space.id;
                session.reveal(SidebarRow::Space { space_id }, cx);
            }
            SearchResult::Workspace(workspace) => session.select_workspace(&workspace.id, cx),
        });
    }

    /// The results stay as they are while the panel leaves.
    fn close(&mut self, cx: &mut Context<Self>) {
        self.is_open = false;
        self.catalog = Catalog::default();
        cx.notify();
    }

    /// Gathers what the open palette searches: what the Session has in memory, and the Tasks
    /// the index has loaded so far.
    fn gather_catalog(&mut self, cx: &App) {
        let mut catalog = catalog(self.session.read(cx));
        catalog.set_tasks(self.task_indexer.read(cx).tasks());
        self.catalog = catalog;
    }

    /// Shows the results of the query as it stands, and tells whether they changed: the
    /// palette is then drawn again.
    fn search(&mut self, cx: &mut Context<Self>) -> bool {
        let results = self.catalog.search(&self.query_input.read(cx).value());
        if results == *self.shown.results() {
            return false;
        }
        self.shown.show(results);
        show_from_the_top(&self.results_scroll);
        cx.notify();
        true
    }

    /// While the palette is open, what the Session loads meanwhile, such as the content of a
    /// Space, becomes searchable. A Session that ends closes the palette.
    fn session_changed(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_open {
            return;
        }
        if is_signed_in(session.read(cx)) {
            self.gather_catalog(cx);
            self.search(cx);
        } else {
            self.focus_before = None;
            self.close(cx);
            window.blur(cx);
        }
    }

    /// While the palette is open, the Tasks a page brings to the index become searchable, and
    /// the footer tells where the index stands.
    fn tasks_changed(&mut self, task_indexer: Entity<TaskIndexer>, cx: &mut Context<Self>) {
        if !self.is_open {
            return;
        }
        self.catalog.set_tasks(task_indexer.read(cx).tasks());
        // The indexer tells only of a change that shows: a page in, or a walk that stopped,
        // which the footer tells even when the results stay as they were.
        if !self.search(cx) {
            cx.notify();
        }
    }

    /// Highlights the result at `index`, as the pointer moves over it.
    pub(super) fn highlight(&mut self, index: usize, cx: &mut Context<Self>) {
        self.move_highlight(|shown| shown.highlight(index), cx);
    }

    /// Goes to the result at `index`, as it is clicked.
    pub(super) fn choose_at(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.shown.highlight(index);
        self.choose(window, cx);
    }

    /// Moves the highlight with `step`, and draws the palette again only when it moved. Tells
    /// whether it did.
    fn move_highlight(
        &mut self,
        step: impl FnOnce(&mut ShownResults),
        cx: &mut Context<Self>,
    ) -> bool {
        let before = self.shown.highlighted_index();
        step(&mut self.shown);
        let moved = self.shown.highlighted_index() != before;
        if moved {
            cx.notify();
        }
        moved
    }

    /// Moves the highlight with an arrow key: the results scroll to keep it in view, which
    /// the pointer never needs, as it highlights the row it is over.
    fn step_highlight(&mut self, step: impl FnOnce(&mut ShownResults), cx: &mut Context<Self>) {
        if self.move_highlight(step, cx) {
            show_highlighted(&self.shown, &self.results_scroll);
        }
    }

    fn on_dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(window, cx);
    }

    fn on_confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.choose(window, cx);
    }

    fn on_highlight_next(&mut self, _: &HighlightNext, _: &mut Window, cx: &mut Context<Self>) {
        self.step_highlight(ShownResults::highlight_next, cx);
    }

    fn on_highlight_previous(
        &mut self,
        _: &HighlightPrevious,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_highlight(ShownResults::highlight_previous, cx);
    }

    /// The ink that dims what the window shows, as far in as `progress`. A click on it closes
    /// the palette. It takes the pointer only while the palette is open, not as it leaves.
    fn scrim(&self, progress: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let ink: Hsla = rgb(INK).into();
        div()
            .id("command-palette-scrim")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(ink.opacity(SCRIM_OPACITY * progress))
            .when(self.is_open, |scrim| {
                scrim
                    .occlude()
                    .on_click(cx.listener(|palette, _, window, cx| palette.dismiss(window, cx)))
            })
    }

    /// The panel, faded in and dropped to its place by `progress` from 0 to 1.
    fn panel(&self, progress: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let body = self.body(window, cx);
        let count = body.is_some().then(|| self.shown.results().count());
        let index = self.task_indexer.read(cx).state();
        v_flex()
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::on_dismiss))
            .on_action(cx.listener(Self::on_confirm))
            .on_action(cx.listener(Self::on_highlight_next))
            .on_action(cx.listener(Self::on_highlight_previous))
            .relative()
            .top(px(-DROP * (1. - progress)))
            .opacity(progress)
            .w(px(PANEL_WIDTH))
            .max_w_full()
            .overflow_hidden()
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded(px(RADIUS_DRAWER))
            .shadow(overlay_shadow())
            .text_color(rgb(INK))
            // A click on the panel is not one on the scrim under it.
            .when(self.is_open, |panel| panel.occlude())
            .child(field_row(&self.query_input))
            .children(body.map(under_a_divider))
            .child(under_a_divider(footer(count, index, &self.task_indexer)))
    }

    /// What stands between the field and the footer: the results, or that the query has none.
    /// Nothing before a query is typed.
    fn body(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.shown.results().count() > 0 {
            let list = results_list(&self.shown, self.is_open, &self.results_scroll, window, cx);
            return Some(list.into_any_element());
        }
        let query = self.query_input.read(cx).value();
        let query = query.trim();
        (!query.is_empty()).then(|| no_results(query).into_any_element())
    }
}

impl Render for CommandPalette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The panel comes in a little slower than it leaves.
        let duration = if self.is_open { OVERLAY } else { QUICK };
        let presence = Presence::new("command-palette", self.is_open)
            .transition(motion::eased(duration))
            .sample(window, cx);
        let layer = div().size_full();
        if !presence.should_render() {
            // Closed, the palette draws nothing and takes no pointer.
            return layer;
        }
        layer
            .flex()
            .justify_center()
            .items_start()
            .pt(px(PANEL_TOP))
            .px(px(WINDOW_MARGIN))
            .child(self.scrim(presence.progress, cx))
            .child(self.panel(presence.progress, window, cx))
    }
}

/// A part of the panel under the line that parts it from the one above.
fn under_a_divider(part: impl IntoElement) -> Div {
    div()
        .flex_none()
        .border_t_1()
        .border_color(rgb(BORDER_SOFT))
        .child(part)
}

/// Toggles `palette` whenever the action is dispatched in `window`: by the shortcut, whatever
/// has the focus, or by the Search row of the sidebar.
fn toggle_on_action(palette: WeakEntity<CommandPalette>, window: AnyWindowHandle, cx: &mut App) {
    cx.on_action(move |_: &Toggle, cx| {
        let palette = palette.clone();
        // The window is borrowed while it dispatches the action: the palette toggles right
        // after. A window or a palette that is gone has nothing to toggle.
        cx.defer(move |cx| {
            window
                .update(cx, |_, window, cx| {
                    palette.update(cx, |palette, cx| palette.toggle(window, cx))
                })
                .ok();
        });
    });
}

fn is_signed_in(session: &Session) -> bool {
    matches!(session.state(), SessionState::SignedIn { .. })
}

/// What the Session has in memory to search: its Workspaces, the Spaces of the Workspace shown,
/// the Folders and Lists of those whose content is loaded, and what was opened most recently in
/// that Workspace.
fn catalog(session: &Session) -> Catalog {
    let SessionState::SignedIn {
        overview: Overview::Loaded(workspaces),
        selection,
        ..
    } = session.state()
    else {
        return Catalog::default();
    };
    let shown = selection.shown_workspace(workspaces);
    let mut catalog = Catalog::new(workspaces, shown, |space_id| {
        match session.space_content(space_id)? {
            SpaceContentState::Loaded(content) => Some(content),
            SpaceContentState::Loading | SpaceContentState::Failed(_) => None,
        }
    });
    if let Some(shown) = shown {
        let recent_items = session.recent_items();
        let workspace_id = &shown.workspace.id;
        catalog.set_recent(
            recent_items.tasks(workspace_id),
            recent_items.lists(workspace_id),
        );
    }
    catalog
}
