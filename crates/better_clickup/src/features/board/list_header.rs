//! The header of the open List: where it sits, Space › Folder, and its name.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, div, px, relative, rgb,
};

use crate::session::SelectedList;
use crate::theme::metrics::RADIUS_PANEL;
use crate::theme::palette::{BORDER, INK, MUTED, SURFACE};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const TITLE_SIZE: f32 = 28.;
const TITLE_LINE_HEIGHT: f32 = 1.15;
const PATH_CHEVRON_SIZE: f32 = 12.;

#[derive(IntoElement)]
pub struct ListHeader {
    space_name: SharedString,
    folder_name: Option<SharedString>,
    name: SharedString,
}

impl ListHeader {
    pub fn new(selected: &SelectedList) -> Self {
        Self {
            space_name: selected.space_name.clone().into(),
            folder_name: selected.folder_name.clone().map(SharedString::from),
            name: selected.list.name.clone().into(),
        }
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
        let title = div()
            .mt(px(2.))
            .display_font()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(TITLE_SIZE))
            .line_height(relative(TITLE_LINE_HEIGHT))
            .text_color(rgb(INK))
            .truncate()
            .child(self.name.clone());
        v_flex()
            .gap(px(14.))
            .py(px(16.))
            .px(px(20.))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded(px(RADIUS_PANEL))
            .child(v_flex().min_w_0().child(self.path()).child(title))
    }
}
