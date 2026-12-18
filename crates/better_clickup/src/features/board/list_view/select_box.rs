//! The box at the start of a row or of the header of a group, which checks its Task, or all the
//! Tasks of the group, for the bulk bar. It eases in while the row is under the pointer, and stays
//! once checked; a group partly checked shows a dash.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    RenderOnce, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::grid::SELECT_WIDTH;

/// Names the box itself, as it shows, for tests.
const BOX_SELECTOR: &str = "select-box";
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
        // Gone once it has faded out: the rows neither checked nor under the pointer draw their
        // place alone, which still takes the press that shows it.
        let shows = checked || self.shown || presence > 0.;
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
            .when(shows, |place| {
                place.child(check_box(ticked, mark).debug_selector(|| BOX_SELECTOR.into()))
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Context, Entity, Render, TestAppContext, VisualTestContext};

    use super::*;
    use crate::features::board::draw_count::most_drawn_a_frame;

    /// Enough frames for the box to fade in or out.
    const FRAMES_TO_FADE: usize = 30;

    /// A row holding a box, under the pointer or not.
    struct Row {
        shown: bool,
    }

    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            SelectBox::new("select", None, |_, _, _| {}).shown(self.shown)
        }
    }

    /// A row drawn in a window, under the pointer when `shown`.
    fn row(shown: bool, cx: &mut TestAppContext) -> (Entity<Row>, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let (row, cx) = cx.add_window_view(|_, _| Row { shown });
        most_drawn_a_frame(FRAMES_TO_FADE, cx);
        (row, cx)
    }

    fn draws_the_box(cx: &mut VisualTestContext) -> bool {
        cx.debug_bounds(BOX_SELECTOR).is_some()
    }

    #[test]
    fn the_box_of_a_row_neither_checked_nor_under_the_pointer_is_not_drawn() {
        let mut cx = TestAppContext::single();
        let (_, cx) = row(false, &mut cx);

        assert!(!draws_the_box(cx));
    }

    #[test]
    fn the_box_of_a_row_under_the_pointer_is_drawn() {
        let mut cx = TestAppContext::single();
        let (_, cx) = row(true, &mut cx);

        assert!(draws_the_box(cx));
    }

    #[test]
    fn the_box_of_a_row_the_pointer_left_fades_out_before_it_goes() {
        let mut cx = TestAppContext::single();
        let (row, cx) = row(true, &mut cx);

        row.update(cx, |row, cx| {
            row.shown = false;
            cx.notify();
        });
        most_drawn_a_frame(1, cx);
        let fading = draws_the_box(cx);
        most_drawn_a_frame(FRAMES_TO_FADE, cx);

        assert_eq!((fading, draws_the_box(cx)), (true, false));
    }
}
