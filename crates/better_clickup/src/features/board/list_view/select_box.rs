//! The box at the start of a row or of the header of a group, which checks its Task, or all the
//! Tasks of the group, for the bulk bar. It eases in while the row is under the pointer, and stays
//! once checked; a group partly checked shows a dash.

use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    RenderOnce, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::grid::SELECT_WIDTH;
use crate::components::{CheckMark, ClickHandler, check_box};
use crate::theme::motion::ease_control;

#[derive(IntoElement)]
pub struct SelectBox {
    id: ElementId,
    /// What the box shows: none while unchecked.
    mark: Option<CheckMark>,
    /// Whether what holds the box is under the pointer, which shows it while unchecked.
    shown: bool,
    on_click: ClickHandler,
}

impl SelectBox {
    /// The box `id`, ticked with `mark` or unchecked with none, which runs `on_click`.
    pub fn new(
        id: impl Into<ElementId>,
        mark: Option<CheckMark>,
        on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            mark,
            shown: false,
            on_click: Box::new(on_click),
        }
    }

    /// Shows the box while it is unchecked.
    pub fn shown(mut self, shown: bool) -> Self {
        self.shown = shown;
        self
    }
}

impl RenderOnce for SelectBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let checked = self.mark.is_some();
        let ticked = ease_control(
            (self.id.clone(), "ticked"),
            f32::from(u8::from(checked)),
            window,
            cx,
        );
        let presence = ease_control(
            (self.id.clone(), "presence"),
            f32::from(u8::from(checked || self.shown)),
            window,
            cx,
        );
        // The mark of the box unchecking stays as it fades.
        let mark = self.mark.unwrap_or(CheckMark::Tick);
        let on_click = self.on_click;
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(SELECT_WIDTH))
            .cursor_pointer()
            .opacity(presence)
            // A press on the box is not a press on its row.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |event, window, cx| on_click(event, window, cx))
            .child(check_box(ticked, mark))
    }
}
