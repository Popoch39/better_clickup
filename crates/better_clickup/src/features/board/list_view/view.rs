//! The view of the rows of the List view, under its header in one panel. Its list builds only the
//! rows on screen, however many Tasks the List holds, and the row of each Task is a view the list
//! caches: a row easing under the pointer draws itself again, and neither the other rows nor the
//! header, which the Board view caches beside this view. This view is not cached, as a cached
//! view draws all those under it again with it: it stays light, and tells the rows to draw again
//! once what they read changes.

use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use clickup::{BoardContent, Status};

use gpui_kit::component::v_flex;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, FontWeight, IntoElement,
    ListAlignment, ListState, ParentElement as _, Pixels, Render, Styled as _, Subscription,
    Window, div, list, px, rgb,
};

use super::columns::{ColumnLayout, column_layout};
use super::folds::GroupFolds;
use super::grid::{
    CHECK_WIDTH, GROUP_HEIGHT, ROW_HEIGHT, ROWS_INSET, SELECT_WIDTH, cell, column_cell, grid_row,
    name_cell,
};
use super::header::TOOLBAR_IDS;
use super::header_view::ListHeaderView;
use super::row_list::{RowContext, group_row, row_element};
use super::row_view::RowViews;
use super::rows::{
    Row, changed_rows, group_starts, group_tasks, insert_draft, list_rows, task_rows_of,
};
use super::skeleton::ListSkeleton;
use crate::features::board::due_date::today;
use crate::features::board::failure::BoardFailure;
use crate::features::board::filter::TaskFilter;
use crate::features::board::filter_empty::FilterEmpty;
use crate::features::board::filter_motion::{FOLD, FilterMotion, Moving, on_screen};
use crate::features::board::filter_toolbar::FilterToolbar;
use crate::features::board::list_summary::{ListProgress, list_progress};
use crate::features::board::new_task_field::NewTaskField;
use crate::features::board::new_task_sheet::NewTaskSheet;
use crate::features::board::state::{Board, BoardState, GroupCheck, Refreshed};
use crate::features::board::task_count::TaskCount;
use crate::format::board_failure_message;
use crate::session::SelectedList;
use crate::theme::metrics::RADIUS_PANEL;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// How far past the bottom of the panel rows are measured ahead of being scrolled into view.
const OVERDRAW: f32 = 600.;
const COLUMN_TITLES_HEIGHT: f32 = 32.;
/// Names the "Clear filter" button of the List view, which shows once the Filter keeps no Task.
pub(in crate::features::board) const CLEAR_FILTER_SELECTOR: &str = "list-view-clear-filter";

pub struct ListView {
    board: Entity<Board>,
    /// The Board view takes the keyboard focus through it, as a Task opens.
    focus: FocusHandle,
    /// The search, Assigned to me, Overdue and how fresh the board is, which the header shows.
    toolbar: Entity<FilterToolbar>,
    /// The header of the List view, a view of its own that the Board view caches beside this one.
    header: Entity<ListHeaderView>,
    /// What the view says in place of the rows once the Filter keeps no Task.
    empty: Entity<FilterEmpty>,
    folds: GroupFolds,
    /// Whether a frame is asked for to move the folding groups on.
    folds_frame: bool,
    /// The rows, as of the last change of the board or of the toolbar.
    rows: Rc<[Row]>,
    /// The Tasks of each group the toolbar keeps, by the index of its Status, as of the same
    /// change.
    group_tasks: Rc<[Rc<[Arc<str>]>]>,
    /// How many of the Tasks of each group are checked, by the index of its Status, as of the
    /// last change of the board.
    group_checks: Rc<[GroupCheck]>,
    /// Where the header of each group lies among the rows, in their order.
    group_starts: Rc<[usize]>,
    /// The [`Board::content_revision`] the rows were last read at.
    rows_revision: u64,
    /// The Status whose field for a new Task was open when the rows were last read.
    rows_draft: Option<String>,
    /// The field for a new Task opened in the Board view, which a row shows in its group.
    new_task: Entity<NewTaskField>,
    /// Where the row of the field for a new Task lies among the rows, while it shows.
    draft_row: Option<usize>,
    /// The columns the rows are laid out on, as of the last change of the board.
    layout: Rc<ColumnLayout>,
    /// Whether the layout follows the columns the user set in ClickUp, which are read after the
    /// board.
    layout_from_clickup: bool,
    /// The scroll of the rows and the height of each, measured as it shows.
    list: ListState,
    /// The rows the Filter just left out or brought back, while they move.
    filter_motion: FilterMotion,
    /// The rows the Filter moves, as of the last change, to draw them.
    moving: Moving,
    /// The views of the rows of the Tasks, each cached apart.
    row_views: RowViews,
    /// Drops the rows the Filter left out once they have folded away; replaced as more leave.
    _settle: Option<gpui_kit::Task<()>>,
    _board_changed: Subscription,
    _board_refreshed: Subscription,
    _filter_changed: Subscription,
}

impl ListView {
    pub fn new(
        selected: SelectedList,
        board: Entity<Board>,
        focus: FocusHandle,
        new_task: Entity<NewTaskField>,
        new_task_sheet: Entity<NewTaskSheet>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = board.read(cx).filter().clone();
        // The field shows the search as it was left in the List, or typed in the Board view.
        let toolbar =
            cx.new(|cx| FilterToolbar::new(TOOLBAR_IDS, board.clone(), focus.clone(), window, cx));
        let empty = cx.new(|cx| FilterEmpty::new(CLEAR_FILTER_SELECTOR, board.clone(), cx));
        // A cached row draws again only once it is notified: reading the board is not enough.
        let board_changed = cx.observe(&board, |view, board, cx| {
            let board = board.read(cx);
            let draft = board.draft_status();
            let columns_read = board.list_columns().is_some() != view.layout_from_clickup;
            if board.content_revision() != view.rows_revision
                || draft != view.rows_draft.as_deref()
                || columns_read
            {
                view.read_rows(cx);
            }
            view.read_group_checks(cx);
            view.draw_again(cx);
        });
        board.update(cx, |board, cx| board.load_list_columns(cx));
        // A Remote change notifies only the views it touched.
        let board_refreshed =
            cx.subscribe(&board, |view: &mut Self, _, refreshed: &Refreshed, cx| {
                if !refreshed.is_empty() {
                    view.read_rows(cx);
                    view.draw_again(cx);
                }
            });
        // A keystroke in the search draws the view again only when it changes the rows.
        let filter_changed = cx.observe(&filter, |view, _, cx| {
            if view.read_rows(cx) {
                view.draw_again(cx);
            }
        });
        let header = cx.new(|_| ListHeaderView::new(selected, toolbar.clone(), new_task_sheet));
        let mut view = Self {
            board,
            focus,
            toolbar,
            header,
            empty,
            folds: GroupFolds::default(),
            folds_frame: false,
            rows: Rc::from([]),
            group_tasks: Rc::from([]),
            group_checks: Rc::from([]),
            group_starts: Rc::from([]),
            rows_revision: 0,
            rows_draft: None,
            new_task,
            draft_row: None,
            layout: Rc::new(ColumnLayout::default()),
            layout_from_clickup: false,
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            filter_motion: FilterMotion::default(),
            moving: Moving::default(),
            row_views: RowViews::default(),
            _settle: None,
            _board_changed: board_changed,
            _board_refreshed: board_refreshed,
            _filter_changed: filter_changed,
        };
        view.read_rows(cx);
        view
    }

    /// Draws the view again, with the rows of the Tasks that may show something else of the
    /// board. Opening a Task, its Comments loading or a Task checked leave the other rows as
    /// they were drawn; a row the list draws elsewhere, on other columns or another day, draws
    /// again of itself.
    fn draw_again(&self, cx: &mut Context<Self>) {
        self.row_views.draw_stale_again(&self.board, cx);
        cx.notify();
    }

    /// Reads the rows again from the board, as the toolbar filters them and the groups fold,
    /// with the field for a new Task in the group it is open at. The list measures again only
    /// the rows that changed, and scrolls the field into view as it moves. Returns whether the
    /// view shows anything else.
    fn read_rows(&mut self, cx: &mut Context<Self>) -> bool {
        let now = cx.background_executor().now();
        let animates = !cx.reduce_motion();
        let board = self.board.read(cx);
        self.rows_revision = board.content_revision();
        self.rows_draft = board.draft_status().map(str::to_owned);
        let BoardState::Loaded(content) = board.state() else {
            self.show_progress(None, cx);
            return false;
        };
        let progress = list_progress(content);
        let filter = board.task_filter(cx);
        let started = self.follow_filter(content, &filter, now, animates);
        let motion = &self.filter_motion;
        let mut rows = list_rows(
            content,
            &filter,
            |status| self.folds.shown_rows(status),
            |task_id| motion.is_leaving(task_id),
        );
        let group_tasks = group_tasks(content, &filter);
        let mut changed = *self.group_tasks != *group_tasks;
        if changed {
            self.group_tasks = group_tasks.into();
        }
        let draft_row = board
            .draft_status()
            .and_then(|draft| {
                content
                    .statuses
                    .iter()
                    .position(|status| status.name == draft)
            })
            .and_then(|status_index| insert_draft(&mut rows, status_index));
        changed |= self.read_layout(board, content);
        changed |= self.take_rows(rows, draft_row);
        changed |= self.read_group_checks(cx);
        self.show_progress(Some(progress), cx);
        if started {
            self._settle = Some(Self::settle_later(cx));
        }
        changed
    }

    /// Reads again how many of the Tasks of each group are checked, once per change of the board
    /// rather than on every frame that draws a header, and returns whether it changed.
    fn read_group_checks(&mut self, cx: &Context<Self>) -> bool {
        let board = self.board.read(cx);
        let checks: Rc<[GroupCheck]> = self
            .group_tasks
            .iter()
            .map(|tasks| board.group_check(tasks))
            .collect();
        if checks == self.group_checks {
            return false;
        }
        self.group_checks = checks;
        true
    }

    /// Reads again the columns the rows are laid out on, and returns whether they changed.
    fn read_layout(&mut self, board: &Board, content: &BoardContent) -> bool {
        let layout = column_layout(board.list_columns(), content);
        self.layout_from_clickup = board.list_columns().is_some();
        if *self.layout == layout {
            return false;
        }
        self.layout = Rc::new(layout);
        true
    }

    /// Has the header show how far the whole List is: `progress`, none until its board loads.
    fn show_progress(&self, progress: Option<ListProgress>, cx: &mut Context<Self>) {
        self.header
            .update(cx, |header, cx| header.show_progress(progress, cx));
    }

    /// Draws again as the clock moves on, so that the due dates of the rows and "Updated … ago"
    /// in the header stay true. The header, cached apart, draws again once its toolbar shows
    /// something else.
    pub fn tick(&mut self, cx: &mut Context<Self>) {
        self.toolbar.update(cx, FilterToolbar::tick);
        self.draw_again(cx);
    }

    /// The header of the List view, which the Board view lays over the rows in their panel.
    pub fn header(&self) -> Entity<ListHeaderView> {
        self.header.clone()
    }

    /// Takes `rows` as the rows of the view, the field for a new Task at `draft_row`, and
    /// returns whether they changed. The list measures again only the rows that changed, and
    /// scrolls the field into view as it moves.
    fn take_rows(&mut self, rows: Vec<Row>, draft_row: Option<usize>) -> bool {
        if let Some((gave_way, came)) = changed_rows(&self.rows, &rows) {
            self.list.splice(gave_way, came);
        }
        if let Some(row) = draft_row.filter(|_| draft_row != self.draft_row) {
            self.list.scroll_to_reveal_item(row);
        }
        self.draft_row = draft_row;
        // A count of a group may change with no row coming or going.
        if *self.rows == *rows {
            return false;
        }
        self.group_starts = group_starts(&rows).into();
        self.rows = rows.into();
        true
    }

    /// Follows the Filter over the Tasks of the board `content`, as `filter` keeps them, at
    /// `now`: the rows on screen that it no longer keeps start to leave, those off screen go at
    /// once, and those it keeps again come back. Returns whether a row started or turned back.
    /// No row moves unless the view `animates`.
    fn follow_filter(
        &mut self,
        content: &BoardContent,
        filter: &TaskFilter,
        now: Instant,
        animates: bool,
    ) -> bool {
        let tasks: Vec<&clickup::Task> = content.tasks.iter().collect();
        let shown = task_rows_on_screen(&self.rows, &self.list, &self.filter_motion);
        let keeps = |task: &clickup::Task| filter.keeps(task, content.is_done(task));
        let started = self
            .filter_motion
            .follow(&tasks, keeps, &shown, now, animates);
        self.moving = self.filter_motion.moving();
        started
    }

    /// Reads the rows again once those the Filter just left out have folded away, and draws
    /// again without them.
    fn settle_later(cx: &mut Context<Self>) -> gpui_kit::Task<()> {
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(FOLD).await;
            // A view already released has no row left to drop.
            view.update(cx, |view, cx| {
                if view.read_rows(cx) {
                    view.draw_again(cx);
                }
            })
            .ok();
        })
    }

    /// Opens the group of the Status `status_index` if it is closed, closes it otherwise: over
    /// a few frames, or at once when the system asks for reduced motion.
    pub fn toggle_group(
        &mut self,
        status_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(status) = self.board.read(cx).statuses().get(status_index).cloned() else {
            return;
        };
        let now = cx.background_executor().now();
        let rows = self.folding_rows(&status, status_index);
        self.folds.toggle(&status, now, !cx.reduce_motion(), rows);
        self.read_rows(cx);
        self.remeasure_folding(cx);
        self.ask_for_folds_frame(window, cx);
        self.draw_again(cx);
    }

    /// The rows of the group of `status`, at `status_index`, that fold as it is toggled, by their
    /// place in it: those on screen as it closes, as many as the screen holds as it opens, from
    /// those it shows while it still closes.
    fn folding_rows(&self, status: &Status, status_index: usize) -> Range<usize> {
        if !self.folds.is_open(status) {
            let start = self.folds.shown_rows(status).start;
            let screen = self.list.viewport_bounds().size.height / px(ROW_HEIGHT);
            return start..start + screen.ceil() as usize + 1;
        }
        let group = task_rows_of(&self.rows, status_index);
        let mut places = on_screen(&self.list)
            .filter(|index| group.contains(index))
            .map(|index| index - group.start);
        let Some(first) = places.next() else {
            return 0..0;
        };
        first..places.last().unwrap_or(first) + 1
    }

    /// Asks for the next frame to move the folding groups on, once.
    fn ask_for_folds_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.folds_frame || !self.folds.is_moving() {
            return;
        }
        self.folds_frame = true;
        cx.on_next_frame(window, |view, window, cx| {
            view.folds_frame = false;
            view.advance_folds(window, cx);
        });
    }

    /// Moves the groups folding on to this frame, ahead of drawing it: drops the rows of a
    /// group done closing, has the list measure again the rows of the others, and asks for the
    /// next frame while any group still moves.
    fn advance_folds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        if self.folds.settle(now) {
            self.read_rows(cx);
        }
        self.remeasure_folding(cx);
        self.ask_for_folds_frame(window, cx);
        self.draw_again(cx);
    }

    /// Has the list measure again the rows of the groups folding, which change height.
    fn remeasure_folding(&self, cx: &Context<Self>) {
        if !self.folds.is_moving() {
            return;
        }
        let statuses = self.board.read(cx).statuses();
        for name in self.folds.moving() {
            if let Some(index) = statuses.iter().position(|status| status.name == name) {
                self.list.remeasure_items(task_rows_of(&self.rows, index));
            }
        }
    }

    /// How far the group of each Status of the board is folded at this frame.
    fn folded(&self, cx: &Context<Self>) -> Rc<[f32]> {
        let now = cx.background_executor().now();
        self.board
            .read(cx)
            .statuses()
            .iter()
            .map(|status| self.folds.folded(status, now))
            .collect()
    }

    /// Puts the keyboard in the search.
    pub fn focus_search(&self, window: &mut Window, cx: &mut App) {
        self.toolbar
            .update(cx, |toolbar, cx| toolbar.focus_search(window, cx));
    }

    /// The rows as the board stands. Each state fades in over the last, in place.
    fn body(&self, cx: &Context<Self>) -> AnyElement {
        match self.board.read(cx).state() {
            BoardState::Loading => fade_in(
                v_flex().flex_1().min_h_0().child(ListSkeleton),
                "list-view-loading",
            )
            .into_any_element(),
            BoardState::Failed(error) => {
                let failure = BoardFailure::new(&self.board, board_failure_message(error));
                fade_in(
                    v_flex().flex_1().min_h_0().child(failure),
                    "list-view-failed",
                )
                .into_any_element()
            }
            BoardState::Loaded(_) => {
                fade_in(self.rows_panel(cx), "list-view-loaded").into_any_element()
            }
        }
    }

    /// The titles of the columns over the rows, the header of the group scrolled under the top
    /// staying there, and, in place of the rows once the Filter keeps no Task, what it says.
    fn rows_panel(&self, cx: &Context<Self>) -> Div {
        self.row_views.start_drawing();
        let context = Rc::new(RowContext {
            board: self.board.clone(),
            view: cx.entity().downgrade(),
            focus: self.focus.clone(),
            folded: self.folded(cx),
            new_task: self.new_task.clone(),
            rows: self.row_views.clone(),
            layout: self.layout.clone(),
            group_tasks: self.group_tasks.clone(),
            group_checks: self.group_checks.clone(),
            today: today(),
            moving: self.moving.clone(),
            now: cx.background_executor().now(),
        });
        let rows = self.rows.clone();
        let row_context = context.clone();
        let rows_list = list(self.list.clone(), move |index, _, cx| {
            row_element(rows.get(index), &row_context, cx)
        })
        .size_full();
        let sticky = self.sticky_group(&context, cx);
        v_flex()
            .flex_1()
            .min_h_0()
            .child(column_titles(&self.layout))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .px(px(ROWS_INSET))
                    .child(rows_list)
                    .children(sticky)
                    .child(self.empty.clone().cached(FilterEmpty::layout())),
            )
    }

    /// The header of the group whose rows are scrolled under the top of the rows, laid over
    /// them there, and pushed up by the header of the next group as it comes; none at the top.
    fn sticky_group(&self, context: &RowContext, cx: &Context<Self>) -> Option<Div> {
        let top = self.list.logical_scroll_top();
        if top.item_ix == 0 && top.offset_in_item <= px(0.) {
            return None;
        }
        let push = self.next_group_push(top.item_ix, top.offset_in_item);
        let (status_index, count) = self.group_at(top.item_ix)?;
        Some(
            div()
                .absolute()
                .top(push)
                .left(px(ROWS_INSET))
                .right(px(ROWS_INSET))
                .child(group_row(
                    status_index,
                    count,
                    "list-sticky-group",
                    context,
                    cx,
                )),
        )
    }
}

impl ListView {
    /// The Status and the count of the group the row `index` belongs to: the last header at or
    /// before it.
    fn group_at(&self, index: usize) -> Option<(usize, TaskCount)> {
        let groups_up_to = self.group_starts.partition_point(|&start| start <= index);
        let header = self.group_starts.get(groups_up_to.checked_sub(1)?)?;
        match self.rows.get(*header)? {
            Row::Group {
                status_index,
                count,
            } => Some((*status_index, *count)),
            Row::Task { .. } | Row::Draft { .. } | Row::End => None,
        }
    }

    /// How far the header of the group after the row `first`, scrolled `offset` under the top,
    /// pushes the header staying at the top up: nothing until it reaches it.
    fn next_group_push(&self, first: usize, offset: Pixels) -> Pixels {
        let next = self
            .group_starts
            .get(self.group_starts.partition_point(|&start| start <= first))
            .copied();
        let bounds = |index| self.list.bounds_for_item(index);
        let (Some(first), Some(next)) = (bounds(first), next.and_then(bounds)) else {
            return px(0.);
        };
        let below_top = next.top() - (first.top() + offset);
        (below_top - px(GROUP_HEIGHT)).min(px(0.))
    }
}

#[cfg(test)]
impl ListView {
    /// How many Tasks the Overdue toggle counts.
    pub(in crate::features::board) fn overdue_count(&self, cx: &gpui_kit::App) -> usize {
        self.toolbar.read(cx).overdue_count()
    }

    /// The ids of the Tasks the rows show, in their order, those leaving left out.
    pub(in crate::features::board) fn task_rows(&self) -> Vec<String> {
        self.rows_of_tasks(false)
    }

    /// The ids of the Tasks whose rows leave as the Filter left them out, in their order.
    pub(in crate::features::board) fn leaving_rows(&self) -> Vec<String> {
        self.rows_of_tasks(true)
    }

    /// The ids of the Tasks of the rows that are `leaving`, or not, in their order.
    fn rows_of_tasks(&self, leaving: bool) -> Vec<String> {
        self.rows
            .iter()
            .filter_map(|row| match row {
                Row::Task { task_id, .. } => Some(task_id),
                Row::Group { .. } | Row::Draft { .. } | Row::End => None,
            })
            .filter(|task_id| self.filter_motion.is_leaving(task_id) == leaving)
            .map(|task_id| task_id.to_string())
            .collect()
    }

    /// How the header of each group counts its Tasks, in their order.
    pub(in crate::features::board) fn group_counts(&self) -> Vec<String> {
        self.rows
            .iter()
            .filter_map(|row| match row {
                Row::Group { count, .. } => Some(count.to_string()),
                Row::Task { .. } | Row::Draft { .. } | Row::End => None,
            })
            .collect()
    }

    /// Scrolls the rows by `distance`, as the wheel does.
    pub(in crate::features::board) fn scroll_rows_by(
        &mut self,
        distance: Pixels,
        cx: &mut Context<Self>,
    ) {
        self.list.scroll_by(distance);
        cx.notify();
    }

    /// What the search field shows.
    pub(in crate::features::board) fn search_text(&self, cx: &gpui_kit::App) -> String {
        self.toolbar.read(cx).search_text(cx)
    }
}

impl Render for ListView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The rows the Filter moves are drawn as they stand at each frame, until they settle.
        if self.moving.is_moving(cx.background_executor().now()) {
            window.request_animation_frame();
        }
        v_flex().size_full().child(self.body(cx))
    }
}

/// The panel of the List view: its `header` over its `rows`, each a cached view of its own.
pub fn list_panel(header: impl IntoElement, rows: impl IntoElement) -> Div {
    v_flex()
        .size_full()
        .bg(rgb(colors().surface))
        .border_1()
        .border_color(rgb(colors().border))
        .rounded(px(RADIUS_PANEL))
        .overflow_hidden()
        .child(header)
        .child(rows)
}

/// The Tasks of `rows` whose rows show on screen in `list`, as it was last drawn, those
/// `motion` takes away left out.
fn task_rows_on_screen<'a>(
    rows: &'a [Row],
    list: &ListState,
    motion: &FilterMotion,
) -> HashSet<&'a str> {
    on_screen(list)
        .filter_map(|index| rows.get(index))
        .filter_map(|row| match row {
            Row::Task { task_id, .. } if !motion.is_leaving(task_id) => Some(&**task_id),
            Row::Task { .. } | Row::Group { .. } | Row::Draft { .. } | Row::End => None,
        })
        .collect()
}

/// The titles of the columns of `layout`, over the rows.
fn column_titles(layout: &ColumnLayout) -> Div {
    let titles = layout.columns.iter().map(|column| {
        column_cell(column.width)
            .min_w_0()
            .truncate()
            .child(column.title.clone())
    });
    grid_row()
        .flex_none()
        .h(px(COLUMN_TITLES_HEIGHT))
        .mx(px(ROWS_INSET))
        .border_b_1()
        .border_color(rgb(colors().border_soft))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(colors().muted))
        .overflow_hidden()
        .child(cell(SELECT_WIDTH))
        .child(cell(CHECK_WIDTH))
        .child(name_cell(layout.name_width).child("Name"))
        .children(titles)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use clickup::{BoardContent, ColumnField, List, ListColumn, ListColumns, StatusKind};
    use gpui_kit::{Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::features::board::draw_count::{most_drawn_a_frame, take_draws};
    use crate::features::board::fixtures::{status_of_kind as status, task};
    use crate::features::board::state::{answer_list_columns, loaded_board};
    use crate::session::change_filter;

    /// How long a frame lasts on a screen at 60 Hz.
    const FRAME: Duration = Duration::from_millis(16);
    /// Enough frames for a group to fold all the way.
    const FRAMES_TO_FOLD: usize = 20;

    /// The List view of a board with a "to do" and a "done" Status holding `tasks`, drawn in a
    /// window.
    fn list_view_of(
        tasks: Vec<clickup::Task>,
        cx: &mut TestAppContext,
    ) -> (Entity<ListView>, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let board = loaded_board(
            cx,
            BoardContent {
                statuses: vec![
                    status("to do", StatusKind::Open),
                    status("done", StatusKind::Done),
                ],
                tasks,
            },
        );
        let selected = SelectedList {
            list: List {
                id: "900".to_owned(),
                name: "Sprint".to_owned(),
                color: None,
            },
            space_name: "Product".to_owned(),
            folder_name: None,
        };
        let (view, cx) = cx.add_window_view(|window, cx| {
            let focus = cx.focus_handle();
            let new_task = cx.new(|cx| NewTaskField::new(board.clone(), window, cx));
            let sheet = cx.new(|cx| NewTaskSheet::new(board.clone(), focus.clone(), window, cx));
            ListView::new(selected, board, focus, new_task, sheet, window, cx)
        });
        cx.run_until_parked();
        (view, cx)
    }

    /// Draws the next `frames` frames.
    fn advance(frames: usize, cx: &mut VisualTestContext) {
        for _ in 0..frames {
            cx.executor().advance_clock(FRAME);
            cx.run_until_parked();
            // Tests have no frame loop: deliver the next frame, as the platform would.
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
                window.refresh();
            });
        }
    }

    /// The ids of the Tasks the rows show, in their order.
    fn task_rows(view: &Entity<ListView>, cx: &mut VisualTestContext) -> Vec<String> {
        view.read_with(cx, |view, _| view.task_rows())
    }

    /// The titles of the columns the rows are laid out on.
    fn column_titles_of(view: &Entity<ListView>, cx: &mut VisualTestContext) -> Vec<String> {
        view.read_with(cx, |view, _| {
            view.layout
                .columns
                .iter()
                .map(|column| column.title.to_string())
                .collect()
        })
    }

    #[test]
    fn the_rows_follow_the_columns_the_user_set_in_clickup_once_they_are_read() {
        let mut cx = TestAppContext::single();
        let (view, cx) = list_view_of(vec![task("a", "to do", 0.)], &mut cx);
        let board = view.read_with(cx, |view, _| view.board.clone());
        let columns = ListColumns {
            name_width: Some(736.),
            columns: vec![
                ListColumn {
                    field: ColumnField::Priority,
                    width: 80.,
                    title: None,
                },
                ListColumn {
                    field: ColumnField::DateCreated,
                    width: 100.,
                    title: None,
                },
            ],
        };

        let before = column_titles_of(&view, cx);
        answer_list_columns(&board, Some(columns), cx);

        assert_eq!(before, ["Assignee", "Due date", "Priority"]);
        assert_eq!(column_titles_of(&view, cx), ["Priority", "Date created"]);
    }

    #[test]
    fn the_tasks_done_start_in_a_closed_group() {
        let mut cx = TestAppContext::single();
        let (view, cx) = list_view_of(vec![task("a", "to do", 0.), task("b", "done", 1.)], &mut cx);

        assert_eq!(task_rows(&view, cx), ["a"]);
    }

    #[test]
    fn a_group_closed_keeps_its_rows_while_it_folds_then_drops_them() {
        let mut cx = TestAppContext::single();
        let (view, cx) = list_view_of(
            vec![task("a", "to do", 0.), task("b", "to do", 1.)],
            &mut cx,
        );

        view.update_in(cx, |view, window, cx| view.toggle_group(0, window, cx));
        advance(1, cx);
        let folding = task_rows(&view, cx);
        advance(FRAMES_TO_FOLD, cx);

        assert_eq!(folding, ["a", "b"]);
        assert!(task_rows(&view, cx).is_empty());
    }

    #[test]
    fn a_closed_group_opened_shows_its_rows_at_once() {
        let mut cx = TestAppContext::single();
        let (view, cx) = list_view_of(vec![task("b", "done", 0.)], &mut cx);

        view.update_in(cx, |view, window, cx| view.toggle_group(1, window, cx));

        assert_eq!(task_rows(&view, cx), ["b"]);
    }

    /// Types `search` in the search of the List of `view`, as the toolbar hands it to the
    /// Filter, and counts how many times the view is told to draw again meanwhile.
    ///
    /// ClickUp answers first the read of the columns the view started as it opened: that read
    /// runs on the network runtime, outside the test executor, so its answer, which draws the
    /// view again, could otherwise land while the search is counted.
    fn draws_searching(search: &str, view: &Entity<ListView>, cx: &mut VisualTestContext) -> usize {
        let board = view.read_with(cx, |view, _| view.board.clone());
        answer_list_columns(&board, None, cx);
        cx.run_until_parked();
        let filter = board.read_with(cx, |board, _| board.filter().clone());
        let drawn = std::rc::Rc::new(std::cell::Cell::new(0));
        let counter = drawn.clone();
        let _observing =
            cx.update(|_, cx| cx.observe(view, move |_, _| counter.set(counter.get() + 1)));
        cx.update(|_, cx| change_filter(&filter, cx, |filter| filter.set_search(search)));
        cx.run_until_parked();
        drawn.get()
    }

    /// The height of the window a long List is drawn in.
    const WINDOW_HEIGHT: f32 = 800.;

    /// The List view of a board holding `count` Tasks to do, more than a window shows, drawn
    /// in a window [`WINDOW_HEIGHT`] high.
    fn long_list_view(
        count: u32,
        cx: &mut TestAppContext,
    ) -> (Entity<ListView>, &mut VisualTestContext) {
        let tasks = (0..count)
            .map(|index| task(&index.to_string(), "to do", f64::from(index)))
            .collect();
        let (view, cx) = list_view_of(tasks, cx);
        cx.simulate_resize(gpui_kit::size(px(1200.), px(WINDOW_HEIGHT)));
        advance(1, cx);
        (view, cx)
    }

    /// Types `search` in the search of the List of `view`, as the toolbar hands it to the
    /// Filter.
    fn search(search: &str, view: &Entity<ListView>, cx: &mut VisualTestContext) {
        let filter = view.read_with(cx, |view, cx| view.board.read(cx).filter().clone());
        cx.update(|_, cx| change_filter(&filter, cx, |filter| filter.set_search(search)));
        cx.run_until_parked();
    }

    /// The most rows a frame of a List [`WINDOW_HEIGHT`] high may draw, however many Tasks it
    /// holds: those on screen, and those the list measures past its bottom.
    const MOST_ROWS_A_FRAME: usize = ((WINDOW_HEIGHT + OVERDRAW) / ROW_HEIGHT) as usize + 1;
    /// Enough frames for the rows to settle.
    const FRAMES_TO_SETTLE: usize = 30;
    /// The Tasks of the long Lists of the tests of what a frame draws.
    const LONG_LIST: u32 = 1000;

    #[test]
    fn a_frame_of_a_long_list_scrolling_draws_the_rows_on_screen_alone() {
        let mut cx = TestAppContext::single();
        let (view, cx) = long_list_view(LONG_LIST, &mut cx);
        take_draws();

        let most = (0..10)
            .map(|_| {
                view.update(cx, |view, _| view.list.scroll_by(px(4. * ROW_HEIGHT)));
                most_drawn_a_frame(1, cx)
            })
            .fold(0, usize::max);

        assert!(most <= MOST_ROWS_A_FRAME, "{most} rows in a frame");
    }

    /// Moves the pointer over the rows, to `y` from the top of the window, and returns the most
    /// rows a frame drew as what the pointer left and entered eased. Nothing draws the whole
    /// window again, as a screen would not.
    fn most_drawn_as_the_pointer_moves_to(y: f32, cx: &mut VisualTestContext) -> usize {
        take_draws();
        cx.simulate_mouse_move(point(px(400.), px(y)), None, Modifiers::none());
        cx.run_until_parked();
        let first = take_draws();
        let others = (0..FRAMES_TO_SETTLE).map(|_| {
            cx.executor().advance_clock(FRAME);
            cx.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
            take_draws()
        });
        others.fold(first, usize::max)
    }

    #[test]
    fn a_frame_of_the_pointer_crossing_the_rows_draws_the_row_left_and_the_row_entered_alone() {
        let mut cx = TestAppContext::single();
        let (_view, cx) = long_list_view(LONG_LIST, &mut cx);
        most_drawn_as_the_pointer_moves_to(400., cx);

        let most = most_drawn_as_the_pointer_moves_to(400. + 3. * ROW_HEIGHT, cx);

        assert!((1..=2).contains(&most), "{most} rows in a frame");
    }

    #[test]
    fn a_task_checked_draws_its_row_again_and_no_other() {
        let mut cx = TestAppContext::single();
        let (view, cx) = long_list_view(LONG_LIST, &mut cx);
        let board = view.read_with(cx, |view, _| view.board.clone());
        take_draws();

        board.update(cx, |board, cx| board.toggle_checked("1", cx));
        cx.run_until_parked();

        assert_eq!(take_draws(), 1);
    }

    #[test]
    fn a_task_opened_after_another_draws_their_two_rows_again_and_no_other() {
        let mut cx = TestAppContext::single();
        let (view, cx) = long_list_view(LONG_LIST, &mut cx);
        let board = view.read_with(cx, |view, _| view.board.clone());
        board.update(cx, |board, cx| board.select_task("1", cx));
        cx.run_until_parked();
        take_draws();

        board.update(cx, |board, cx| board.select_task("2", cx));
        cx.run_until_parked();

        assert_eq!(take_draws(), 2);
    }

    #[test]
    fn a_task_renamed_draws_its_row_again() {
        let mut cx = TestAppContext::single();
        let (view, cx) = long_list_view(3, &mut cx);
        let board = view.read_with(cx, |view, _| view.board.clone());
        take_draws();

        board.update(cx, |board, cx| board.rename_task("1", "Renamed", cx));
        cx.run_until_parked();

        assert!(take_draws() >= 1, "no row drawn again");
    }

    #[test]
    fn a_frame_of_a_search_leaving_out_most_of_a_long_list_draws_the_rows_on_screen_alone() {
        let mut cx = TestAppContext::single();
        let (view, cx) = long_list_view(LONG_LIST, &mut cx);
        take_draws();

        search("Task 999", &view, cx);
        let most = most_drawn_a_frame(FRAMES_TO_SETTLE, cx);

        assert!(most <= MOST_ROWS_A_FRAME, "{most} rows in a frame");
    }

    #[test]
    fn a_frame_of_a_long_list_coming_back_as_the_search_is_cleared_draws_the_rows_on_screen_alone()
    {
        let mut cx = TestAppContext::single();
        let (view, cx) = long_list_view(LONG_LIST, &mut cx);
        search("Task 999", &view, cx);
        most_drawn_a_frame(FRAMES_TO_SETTLE, cx);

        search("", &view, cx);
        let most = most_drawn_a_frame(FRAMES_TO_SETTLE, cx);

        assert!(most <= MOST_ROWS_A_FRAME, "{most} rows in a frame");
    }

    #[test]
    fn a_frame_of_a_long_group_closing_draws_the_rows_on_screen_alone() {
        let mut cx = TestAppContext::single();
        let (view, cx) = long_list_view(LONG_LIST, &mut cx);
        take_draws();

        view.update_in(cx, |view, window, cx| view.toggle_group(0, window, cx));
        let most = most_drawn_a_frame(FRAMES_TO_SETTLE, cx);

        assert!(most <= MOST_ROWS_A_FRAME, "{most} rows in a frame");
    }

    #[test]
    fn a_frame_of_a_long_group_opening_draws_the_rows_on_screen_alone() {
        let mut cx = TestAppContext::single();
        let (view, cx) = long_list_view(LONG_LIST, &mut cx);
        view.update_in(cx, |view, window, cx| view.toggle_group(0, window, cx));
        most_drawn_a_frame(FRAMES_TO_SETTLE, cx);

        view.update_in(cx, |view, window, cx| view.toggle_group(0, window, cx));
        let most = most_drawn_a_frame(FRAMES_TO_SETTLE, cx);

        assert!(most <= MOST_ROWS_A_FRAME, "{most} rows in a frame");
    }

    #[test]
    fn a_row_belongs_to_the_group_of_the_last_header_at_or_before_it() {
        let mut cx = TestAppContext::single();
        let tasks = (0..60)
            .map(|index| {
                let status = if index < 30 { "to do" } else { "done" };
                task(&index.to_string(), status, f64::from(index))
            })
            .collect();
        let (view, cx) = list_view_of(tasks, &mut cx);
        view.update_in(cx, |view, window, cx| view.toggle_group(1, window, cx));
        most_drawn_a_frame(FRAMES_TO_SETTLE, cx);

        let groups = view.read_with(cx, |view, _| {
            [0, 30, 31, 61].map(|row| view.group_at(row).map(|(status, _)| status))
        });

        assert_eq!(groups, [Some(0), Some(0), Some(1), Some(1)]);
    }

    #[test]
    fn a_search_folds_away_the_rows_on_screen_alone() {
        let mut cx = TestAppContext::single();
        let (view, cx) = long_list_view(200, &mut cx);
        // A row more than the window holds whole, as the first and the last may show in part.
        let on_screen = (WINDOW_HEIGHT / ROW_HEIGHT) as usize + 1;

        search("Task 199", &view, cx);

        let leaving = view.read_with(cx, |view, _| view.leaving_rows().len());
        assert!(
            (1..=on_screen).contains(&leaving),
            "{leaving} rows fold away"
        );
    }

    #[test]
    fn a_search_that_keeps_the_same_rows_draws_the_list_view_no_more() {
        let mut cx = TestAppContext::single();
        let (view, cx) = list_view_of(vec![task("a", "to do", 0.), task("b", "done", 1.)], &mut cx);

        assert_eq!(draws_searching("task", &view, cx), 0);
    }

    #[test]
    fn a_search_that_hides_a_row_draws_the_list_view_again() {
        let mut cx = TestAppContext::single();
        let (view, cx) = list_view_of(vec![task("a", "to do", 0.), task("b", "done", 1.)], &mut cx);

        assert_eq!(draws_searching("task b", &view, cx), 1);
    }
}
