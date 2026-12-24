//! The header of the open List: where it sits, Space › Folder, its name, how far it is, who
//! works in it, and the toolbar that searches its Tasks, keeps those of the Authorized User or
//! the overdue ones alone, and says how fresh its board is.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, relative, rgb,
};

use std::rc::Rc;

use super::filter_toolbar::ToolbarIds;
use super::list_summary::{ListProgress, ListSummary};
use crate::components::{AvatarStack, ProgressRing};
use crate::session::SelectedList;
use crate::theme::metrics::RADIUS_PANEL;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const TITLE_SIZE: f32 = 28.;
const TITLE_LINE_HEIGHT: f32 = 1.15;
const PATH_CHEVRON_SIZE: f32 = 12.;
/// The name block keeps this width before the summary wraps under it.
const NAME_MIN_WIDTH: f32 = 200.;
const DONE_COUNT_SIZE: f32 = 20.;
const DIVIDER_HEIGHT: f32 = 32.;
const AVATAR_SIDE: f32 = 30.;
/// Names the search field of the Board view, for tests.
pub(super) const SEARCH_SELECTOR: &str = "board-view-search";
/// Names the button of the Filter menu of the Board view, for tests.
pub(super) const FILTER_SELECTOR: &str = "board-view-filter";
/// Names the Assigned to me switch of the Board view and its knob, for tests.
pub(super) const ASSIGNED_SELECTOR: &str = "board-view-assigned-to-me";
pub(super) const ASSIGNED_KNOB_SELECTOR: &str = "board-view-assigned-to-me-knob";
/// Names the Overdue toggle of the Board view, for tests.
pub(super) const OVERDUE_SELECTOR: &str = "board-view-overdue";
/// What names the controls of the toolbar of the Board view.
pub(super) const TOOLBAR_IDS: ToolbarIds = ToolbarIds {
    search: SEARCH_SELECTOR,
    filter: FILTER_SELECTOR,
    assigned_to_me: ASSIGNED_SELECTOR,
    assigned_to_me_knob: ASSIGNED_KNOB_SELECTOR,
    overdue: OVERDUE_SELECTOR,
};

#[derive(IntoElement)]
pub struct ListHeader {
    selected: SelectedList,
    /// How far the List is and who works in it, once its board has loaded.
    summary: Option<Rc<ListSummary>>,
    /// The toolbar of the Filter, a view of its own.
    toolbar: AnyElement,
}

impl ListHeader {
    pub fn new(
        selected: &SelectedList,
        summary: Option<Rc<ListSummary>>,
        toolbar: impl IntoElement,
    ) -> Self {
        Self {
            selected: selected.clone(),
            summary,
            toolbar: toolbar.into_any_element(),
        }
    }
}

impl RenderOnce for ListHeader {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let name = list_name(&self.selected).flex_1().min_w(px(NAME_MIN_WIDTH));
        let summary = self
            .summary
            .as_deref()
            .map(|summary| list_summary(&self.selected.list.id, summary));
        v_flex()
            .gap(px(14.))
            .py(px(16.))
            .px(px(20.))
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(rgb(colors().border))
            .rounded(px(RADIUS_PANEL))
            .child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(20.))
                    .child(name)
                    .children(summary),
            )
            .child(self.toolbar)
    }
}

/// Where the List sits, Space › Folder, over its name: the top left of the header of each view.
pub(super) fn list_name(selected: &SelectedList) -> Div {
    let folder_name = selected.folder_name.clone().map(SharedString::from);
    v_flex()
        .child(list_path(selected.space_name.clone().into(), folder_name))
        .child(list_title(selected.list.name.clone().into()))
}

fn list_title(name: SharedString) -> impl IntoElement {
    div()
        .mt(px(2.))
        .title_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .line_height(relative(TITLE_LINE_HEIGHT))
        .text_color(rgb(colors().ink))
        .truncate()
        .child(name)
}

/// Space › Folder, or the Space alone for a List in no Folder.
fn list_path(space_name: SharedString, folder_name: Option<SharedString>) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(space_name)
        .when_some(folder_name, |path, folder_name| {
            path.child(Icon::new(IconName::ChevronRight).size(px(PATH_CHEVRON_SIZE)))
                .child(folder_name)
        })
}

/// How far the List is and who works in it, once its board has loaded. It fades in with the
/// board; while the board reloads, it steps aside.
fn list_summary(list_id: &str, summary: &ListSummary) -> impl IntoElement {
    let people = (!summary.assignees.is_empty()).then(|| {
        h_flex()
            .items_center()
            .gap(px(20.))
            .child(divider())
            .child(AvatarStack::new(&summary.assignees, px(AVATAR_SIDE)))
    });
    let row = h_flex()
        .flex_none()
        .items_center()
        .gap(px(20.))
        .child(progress(list_id, summary.progress))
        .children(people);
    fade_in(row, "list-summary")
}

/// The ring of done Tasks, and "done/total done" beside it.
fn progress(list_id: &str, progress: ListProgress) -> impl IntoElement {
    let count = div()
        .title_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(DONE_COUNT_SIZE))
        .line_height(relative(1.))
        .text_color(rgb(colors().ink))
        .child(format!("{}/{}", progress.done, progress.total));
    let label = div()
        .mt(px(3.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child("done");
    h_flex()
        .items_center()
        .gap(px(10.))
        .child(ProgressRing::new(
            SharedString::from(format!("list-progress-{list_id}")),
            progress.done,
            progress.total,
        ))
        .child(v_flex().child(count).child(label))
}

/// The thin rule between the progress and the people.
fn divider() -> impl IntoElement {
    div()
        .flex_none()
        .w(px(1.))
        .h(px(DIVIDER_HEIGHT))
        .bg(rgb(colors().border))
}
