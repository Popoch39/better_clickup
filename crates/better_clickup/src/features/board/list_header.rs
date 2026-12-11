//! The header of the open List: where it sits, Space › Folder, its name, how far it is, who
//! works in it, and how fresh its board is.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Entity, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, relative, rgb,
};

use std::rc::Rc;

use super::list_summary::{ListProgress, ListSummary};
use super::state::Board;
use super::updated_label::UpdatedLabel;
use crate::components::{AvatarStack, ProgressRing};
use crate::session::SelectedList;
use crate::theme::metrics::RADIUS_PANEL;
use crate::theme::motion::fade_in;
use crate::theme::palette::{BORDER, INK, MUTED, SURFACE};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const TITLE_SIZE: f32 = 28.;
const TITLE_LINE_HEIGHT: f32 = 1.15;
const PATH_CHEVRON_SIZE: f32 = 12.;
/// The name block keeps this width before the summary wraps under it.
const NAME_MIN_WIDTH: f32 = 200.;
const DONE_COUNT_SIZE: f32 = 20.;
const DIVIDER_HEIGHT: f32 = 32.;
const AVATAR_SIDE: f32 = 30.;

#[derive(IntoElement)]
pub struct ListHeader {
    space_name: SharedString,
    folder_name: Option<SharedString>,
    list_id: String,
    name: SharedString,
    board: Entity<Board>,
    /// How far the List is and who works in it, once its board has loaded.
    summary: Option<Rc<ListSummary>>,
}

impl ListHeader {
    pub fn new(
        selected: &SelectedList,
        board: &Entity<Board>,
        summary: Option<Rc<ListSummary>>,
    ) -> Self {
        Self {
            space_name: selected.space_name.clone().into(),
            folder_name: selected.folder_name.clone().map(SharedString::from),
            list_id: selected.list.id.clone(),
            name: selected.list.name.clone().into(),
            board: board.clone(),
            summary,
        }
    }

    fn title(&self) -> impl IntoElement {
        div()
            .mt(px(2.))
            .display_font()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(TITLE_SIZE))
            .line_height(relative(TITLE_LINE_HEIGHT))
            .text_color(rgb(INK))
            .truncate()
            .child(self.name.clone())
    }

    /// Space › Folder, or the Space alone for a List in no Folder.
    fn path(&self) -> impl IntoElement {
        h_flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(rgb(MUTED))
            .child(self.space_name.clone())
            .when_some(self.folder_name.clone(), |path, folder_name| {
                path.child(Icon::new(IconName::ChevronRight).size(px(PATH_CHEVRON_SIZE)))
                    .child(folder_name)
            })
    }
}

impl RenderOnce for ListHeader {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let name = v_flex()
            .flex_1()
            .min_w(px(NAME_MIN_WIDTH))
            .child(self.path())
            .child(self.title());
        let summary = self
            .summary
            .as_deref()
            .map(|summary| list_summary(&self.list_id, summary));
        v_flex()
            .gap(px(14.))
            .py(px(16.))
            .px(px(20.))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded(px(RADIUS_PANEL))
            .child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(20.))
                    .child(name)
                    .children(summary),
            )
            .child(toolbar(&self.board))
    }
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
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(DONE_COUNT_SIZE))
        .line_height(relative(1.))
        .text_color(rgb(INK))
        .child(format!("{}/{}", progress.done, progress.total));
    let label = div()
        .mt(px(3.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(MUTED))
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
        .bg(rgb(BORDER))
}

/// The row under the title. It only says how fresh the board is, at its right end.
fn toolbar(board: &Entity<Board>) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap(px(6.))
        .child(div().flex_1())
        .child(UpdatedLabel::new(board))
}
