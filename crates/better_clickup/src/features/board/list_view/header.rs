//! The header of the List view, the top of its panel: where the List sits and its name, how far
//! it is as a thin bar easing to its value, the button that creates a Task, and the toolbar that searches its Tasks, keeps the
//! overdue ones alone, and says how fresh the board is.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, BoxShadow, Entity, Focusable as _, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Styled as _, Window, div, px, rgb,
};

use crate::components::{Button, ButtonKind, HoverSurface, ProgressBar, done_fraction};
use crate::features::board::list_header::list_name;
use crate::features::board::list_summary::ListProgress;
use crate::features::board::new_task_sheet::NewTaskSheet;
use crate::features::board::state::Board;
use crate::features::board::updated_label::UpdatedLabel;
use crate::session::SelectedList;
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::motion::{PROGRESS, ease_control, eased};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE, Typography as _};

const PROGRESS_WIDTH: f32 = 96.;
const SEARCH_WIDTH: f32 = 240.;
const CONTROL_HEIGHT: f32 = 32.;
const TOOL_ICON_SIZE: f32 = 15.;
/// The accent ring around the search field while it takes typing.
const FOCUS_RING: f32 = 2.;

/// What the header says of the whole List once its board has loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListFigures {
    pub progress: ListProgress,
    /// How many Tasks are past their due date.
    pub overdue: usize,
}

type ToggleHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct ListViewHeader {
    selected: SelectedList,
    board: Entity<Board>,
    search: Entity<InputState>,
    new_task: Entity<NewTaskSheet>,
    figures: Option<ListFigures>,
    overdue_only: bool,
    on_overdue: ToggleHandler,
}

impl ListViewHeader {
    pub fn new(
        selected: &SelectedList,
        board: &Entity<Board>,
        search: &Entity<InputState>,
        new_task: &Entity<NewTaskSheet>,
        figures: Option<ListFigures>,
    ) -> Self {
        Self {
            selected: selected.clone(),
            board: board.clone(),
            search: search.clone(),
            new_task: new_task.clone(),
            figures,
            overdue_only: false,
            on_overdue: Rc::new(|_, _| {}),
        }
    }

    /// Shows the overdue filter on or off, and what switches it.
    pub fn overdue_filter(
        mut self,
        on: bool,
        toggle: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.overdue_only = on;
        self.on_overdue = Rc::new(toggle);
        self
    }
}

impl RenderOnce for ListViewHeader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let progress = self
            .figures
            .map(|figures| progress(figures.progress, window, cx));
        let overdue = self.figures.map_or(0, |figures| figures.overdue);
        let toolbar = h_flex()
            .items_center()
            .gap(px(6.))
            .child(SearchField { state: self.search })
            .child(overdue_filter(overdue, self.overdue_only, self.on_overdue))
            .child(div().flex_1())
            .child(UpdatedLabel::new(&self.board));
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
            .child(toolbar)
    }
}

/// The bar of done Tasks, easing to its value, and "done of total done".
fn progress(progress: ListProgress, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let target = done_fraction(progress.done, progress.total);
    let fraction = transition("list-view-progress", target, eased(PROGRESS), window, cx);
    let count = div()
        .display_font()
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

/// "Overdue" and how many Tasks are, which keeps them alone while it is on.
fn overdue_filter(count: usize, on: bool, toggle: ToggleHandler) -> impl IntoElement {
    let count = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().danger))
        .child(count.to_string());
    HoverSurface::new("list-view-overdue", px(RADIUS_CONTROL))
        .when(on, |filter| filter.resting(rgb(colors().hover)))
        .foreground(rgb(colors().text_strong))
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(CONTROL_HEIGHT))
        .px(px(10.))
        .on_click(move |_, window, cx| toggle(window, cx))
        .child(Icon::new(IconName::Funnel).size(px(TOOL_ICON_SIZE)))
        .child("Overdue")
        .child(count)
}

/// The field that searches the Tasks by name: a grey well, white with an accent ring while it
/// takes typing.
#[derive(IntoElement)]
struct SearchField {
    state: Entity<InputState>,
}

impl RenderOnce for SearchField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focused = self.state.read(cx).focus_handle(cx).is_focused(window);
        let fill_target: Hsla = rgb(if focused {
            colors().surface
        } else {
            colors().background
        })
        .into();
        let fill = ease_control("list-view-search-fill", fill_target, window, cx);
        let ring = ease_control(
            "list-view-search-ring",
            if focused { 1. } else { 0. },
            window,
            cx,
        );
        let input = Input::new(&self.state)
            .appearance(false)
            .p_0()
            .flex_1()
            .text_size(px(TEXT_SIZE));
        h_flex()
            .id("list-view-search")
            .flex_none()
            .items_center()
            .gap(px(8.))
            .w(px(SEARCH_WIDTH))
            .h(px(CONTROL_HEIGHT))
            .px(px(12.))
            .rounded(px(RADIUS_CONTROL))
            .bg(fill)
            .text_color(rgb(colors().muted))
            .when(ring > 0., |field| field.shadow(focus_ring(ring)))
            .child(Icon::new(IconName::Search).size(px(TOOL_ICON_SIZE)))
            .child(input)
    }
}

/// The accent ring of the focused search field, `strength` of the way in.
fn focus_ring(strength: f32) -> Vec<BoxShadow> {
    let accent: Hsla = rgb(colors().accent).into();
    vec![BoxShadow::new(px(0.), px(0.), accent.opacity(strength)).spread_radius(px(FOCUS_RING))]
}
