//! The header of the List view, the top of its panel: where the List sits and its name, how far
//! it is as a thin bar easing to its value, the button that creates a Task, and the toolbar that
//! searches its Tasks, keeps those of the Authorized User or the overdue ones alone, and says how
//! fresh the board is.

use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    App, Entity, FontWeight, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, div,
    px, rgb,
};

use crate::components::{Button, ButtonKind, ProgressBar, done_fraction};
use crate::features::board::filter_toolbar::{FilterToolbar, ToolbarIds};
use crate::features::board::list_header::list_name;
use crate::features::board::list_summary::ListProgress;
use crate::features::board::new_task_sheet::NewTaskSheet;
use crate::session::SelectedList;
use crate::theme::motion::{PROGRESS, eased};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE, Typography as _};

const PROGRESS_WIDTH: f32 = 96.;
const CONTROL_HEIGHT: f32 = 32.;
const TOOL_ICON_SIZE: f32 = 15.;
/// Names the search field of the List view, for tests.
pub(in crate::features::board) const SEARCH_SELECTOR: &str = "list-view-search";
/// Names the Assigned to me switch of the List view and its knob, for tests.
pub(in crate::features::board) const ASSIGNED_SELECTOR: &str = "list-view-assigned-to-me";
pub(in crate::features::board) const ASSIGNED_KNOB_SELECTOR: &str = "list-view-assigned-to-me-knob";
/// Names the Overdue toggle of the List view, for tests.
pub(in crate::features::board) const OVERDUE_SELECTOR: &str = "list-view-overdue";
/// What names the controls of the toolbar of the List view.
pub(super) const TOOLBAR_IDS: ToolbarIds = ToolbarIds {
    search: SEARCH_SELECTOR,
    assigned_to_me: ASSIGNED_SELECTOR,
    assigned_to_me_knob: ASSIGNED_KNOB_SELECTOR,
    overdue: OVERDUE_SELECTOR,
};

/// What the header says of the List once its board has loaded: how far the whole List is, and
/// what the Overdue toggle counts under the Filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListFigures {
    pub progress: ListProgress,
    /// How many Tasks the Filter would keep with Overdue on, which the Overdue toggle shows.
    pub overdue: usize,
}

#[derive(IntoElement)]
pub struct ListViewHeader {
    selected: SelectedList,
    toolbar: FilterToolbar,
    new_task: Entity<NewTaskSheet>,
    figures: Option<ListFigures>,
}

impl ListViewHeader {
    pub fn new(
        selected: &SelectedList,
        toolbar: FilterToolbar,
        new_task: &Entity<NewTaskSheet>,
        figures: Option<ListFigures>,
    ) -> Self {
        Self {
            selected: selected.clone(),
            toolbar,
            new_task: new_task.clone(),
            figures,
        }
    }
}

impl RenderOnce for ListViewHeader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let progress = self
            .figures
            .map(|figures| progress(figures.progress, window, cx));
        v_flex()
            .flex_none()
            .gap(px(14.))
            .pt(px(16.))
            .px(px(20.))
            .pb(px(12.))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(16.))
                    .child(list_name(&self.selected).flex_1().min_w_0())
                    .children(progress)
                    .child(new_task_button(self.new_task)),
            )
            .child(self.toolbar)
    }
}

/// The bar of done Tasks, easing to its value, and "done of total done".
fn progress(progress: ListProgress, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let target = done_fraction(progress.done, progress.total);
    let fraction = transition("list-view-progress", target, eased(PROGRESS), window, cx);
    let count = div()
        .data_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TEXT_SIZE))
        .text_color(rgb(colors().ink))
        .child(progress.done.to_string());
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .child(ProgressBar::filled(fraction).w(px(PROGRESS_WIDTH)))
        .child(
            h_flex()
                .items_baseline()
                .gap(px(4.))
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(colors().muted))
                .child(count)
                .child(format!("of {} done", progress.total)),
        )
}

/// "New task", which opens the field for a new Task at the end of the first group.
fn new_task_button(new_task: Entity<NewTaskSheet>) -> impl IntoElement {
    Button::new("list-view-new-task", ButtonKind::Accent, "New task")
        .hug()
        .height(CONTROL_HEIGHT)
        .leading(|_| Icon::new(IconName::Plus).size(px(TOOL_ICON_SIZE)))
        .on_click(move |_, window, cx| {
            new_task.update(cx, |sheet, cx| sheet.open(None, window, cx))
        })
}
