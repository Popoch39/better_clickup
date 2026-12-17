//! The panel of the quantity popover: the field the quantity is typed in, what can be typed or
//! that it does not read, and the button that clears the quantity. A view of its own, kept while
//! its opener shows. Not cached: it opens inside cached views, see
//! [`sized_panel`](super::super::popover_surface::sized_panel).

use gpui_kit::component::h_flex;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, Div, ElementId, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StyleRefinement, Styled as _,
    Subscription, Window, div, px, rgb,
};

use super::quantity::{Quantity, Typed};
use crate::components::{Button, ButtonKind, TextField, section_title};
use crate::features::board::state::Board;
use crate::features::board::task_detail::popover_surface::{enter, surface};
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const PANEL_WIDTH: f32 = 256.;
const PADDING: f32 = 6.;
const TITLE_HEIGHT: f32 = 28.;
const FIELD_HEIGHT: f32 = 40.;
const FOOTER_HEIGHT: f32 = 40.;
const CLEAR_HEIGHT: f32 = 28.;
/// The edge of the panel, above and below.
const EDGES: f32 = 2.;
const PANEL_HEIGHT: f32 = EDGES + PADDING + TITLE_HEIGHT + FIELD_HEIGHT + FOOTER_HEIGHT + PADDING;

/// The Task whose quantity the panel sets, once it opened.
struct Target {
    board: Entity<Board>,
    task_id: String,
}

pub struct QuantityPanel {
    quantity: Quantity,
    target: Option<Target>,
    open: bool,
    /// Tells one opening from the next, so that each plays its entrance.
    openings: u64,
    /// The field the quantity is typed in, made as the panel first opens: a board has many
    /// Tasks whose popover may never open.
    field: Option<Entity<InputState>>,
    /// Whether the Task had the quantity as the panel opened, which offers to clear it.
    had_value: bool,
    /// Whether Enter met a text that does not read, until the text changes.
    refused: bool,
    focus_handle: FocusHandle,
    _field_changed: Option<Subscription>,
}

impl QuantityPanel {
    pub fn new(quantity: Quantity, cx: &mut Context<Self>) -> Self {
        Self {
            quantity,
            target: None,
            open: false,
            openings: 0,
            field: None,
            had_value: false,
            refused: false,
            focus_handle: cx.focus_handle(),
            _field_changed: None,
        }
    }

    /// Where the panel lies: its own size.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .w(px(PANEL_WIDTH))
            .h(px(PANEL_HEIGHT))
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    /// Opens on the quantity of the Task `task_id` of `board`, written in the field and
    /// selected, so that typing replaces it.
    pub fn open(
        &mut self,
        board: Entity<Board>,
        task_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = board
            .read(cx)
            .task(task_id)
            .and_then(|task| self.quantity.label(task));
        let field = self.field_input(window, cx);
        field.update(cx, |field, cx| {
            field.set_value(current.clone().unwrap_or_default(), window, cx);
            field.select_all(window, cx);
            field.focus(window, cx);
        });
        self.had_value = current.is_some();
        self.refused = false;
        self.target = Some(Target {
            board,
            task_id: task_id.to_owned(),
        });
        self.open = true;
        self.openings += 1;
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            cx.notify();
        }
    }

    /// Sets the quantity to what was typed, and closes; stays open on a text that does not
    /// read, telling so.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        let typed = self.field.as_ref().map_or(Typed::Clear, |field| {
            self.quantity.read(&field.read(cx).value())
        });
        if typed == Typed::Invalid {
            self.refused = true;
            cx.notify();
            return;
        }
        self.set(typed, cx);
    }

    /// Clears the quantity, and closes.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set(Typed::Clear, cx);
    }

    fn set(&mut self, typed: Typed, cx: &mut Context<Self>) {
        if let Some(Target { board, task_id }) = &self.target {
            let quantity = self.quantity;
            board.update(cx, |board, cx| quantity.set(board, task_id, typed, cx));
        }
        self.close(cx);
    }

    /// The field, made the first time it is needed.
    fn field_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(field) = &self.field {
            return field.clone();
        }
        let placeholder = self.quantity.placeholder();
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        self._field_changed = Some(cx.subscribe(&field, |panel, _, event, cx| match event {
            InputEvent::PressEnter { .. } => panel.save(cx),
            InputEvent::Change if panel.refused => {
                panel.refused = false;
                cx.notify();
            }
            _ => {}
        }));
        self.field = Some(field.clone());
        field
    }

    /// What can be typed, or that what was typed does not read, faded in as it changes, and the
    /// button that clears the quantity when the Task has it.
    fn footer(&self, cx: &mut Context<Self>) -> Div {
        let (key, text, color) = if self.refused {
            (1, self.quantity.refusal(), colors().invalid)
        } else {
            (0, self.quantity.hint(), colors().muted)
        };
        let note = div()
            .min_w_0()
            .truncate()
            .text_color(rgb(color))
            .child(SharedString::from(text));
        h_flex()
            .flex_none()
            .h(px(FOOTER_HEIGHT))
            .items_center()
            .gap(px(8.))
            .px(px(PADDING + 4.))
            .text_size(px(SMALL_TEXT_SIZE))
            .child(div().flex_1().min_w_0().child(fade_in(
                note,
                ElementId::NamedInteger("quantity-note".into(), key),
            )))
            .when(self.had_value, |footer| {
                footer.child(
                    Button::new("quantity-clear", ButtonKind::Ghost, "Clear")
                        .hug()
                        .height(CLEAR_HEIGHT)
                        .on_click(cx.listener(|panel, _, _, cx| panel.clear(cx))),
                )
            })
    }
}

impl Render for QuantityPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = section_title(self.quantity.title())
            .flex_none()
            .flex()
            .items_end()
            .h(px(TITLE_HEIGHT))
            .px(px(PADDING + 4.))
            .pb(px(6.));
        let field = self.field.as_ref().map(|field| {
            div()
                .flex_none()
                .px(px(PADDING))
                .child(TextField::new("quantity-field", field).invalid(self.refused))
        });
        let surface = surface()
            .track_focus(&self.focus_handle)
            .pt(px(PADDING))
            .child(title)
            .children(field)
            .child(self.footer(cx));
        enter(surface, "quantity-menu-enter", self.openings)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use clickup::BoardContent;
    use gpui_kit::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::loaded_board;

    /// A board of one Task, `a`, estimated at an hour, of three points.
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        // The field reads the theme gpui-kit installs.
        cx.update(gpui_kit::init);
        let mut a = task("a", "to do", 0.);
        a.time_estimate = Some(Duration::from_secs(3_600));
        a.points = Some(3.);
        loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![a],
            },
        )
    }

    /// The panel of `quantity` drawn alone in a window, open on the Task `a` of `board`.
    fn open_panel<'a>(
        board: &Entity<Board>,
        quantity: Quantity,
        cx: &'a mut TestAppContext,
    ) -> (Entity<QuantityPanel>, &'a mut VisualTestContext) {
        let (panel, cx) = cx.add_window_view(|_, cx| QuantityPanel::new(quantity, cx));
        panel.update_in(cx, |panel, window, cx| {
            panel.open(board.clone(), "a", window, cx)
        });
        cx.run_until_parked();
        (panel, cx)
    }

    /// Types `text` in the field of `panel`, in place of what it holds.
    fn type_in(panel: &Entity<QuantityPanel>, text: &str, cx: &mut VisualTestContext) {
        panel.update_in(cx, |panel, window, cx| {
            if let Some(field) = panel.field.clone() {
                field.update(cx, |field, cx| field.set_value(text.to_owned(), window, cx));
            }
        });
    }

    fn estimate(board: &Entity<Board>, cx: &VisualTestContext) -> Option<Duration> {
        board.read_with(cx, |board, _| {
            board.task("a").and_then(|task| task.time_estimate)
        })
    }

    #[test]
    fn the_field_opens_on_the_estimate_of_the_task() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, Quantity::Estimate, &mut cx);

        let shown = panel.read_with(cx, |panel, cx| {
            panel.field.as_ref().map(|field| field.read(cx).value())
        });

        assert_eq!(shown.as_deref(), Some("1h"));
    }

    // The board of these tests sends its changes to a ClickUp that refuses them at once, and
    // parking runs that answer: what a save does is read on the board before.
    #[test]
    fn saving_sets_the_estimate_typed_and_closes() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, Quantity::Estimate, &mut cx);
        type_in(&panel, "2h 30m", cx);

        panel.update(cx, |panel, cx| panel.save(cx));

        assert_eq!(estimate(&board, cx), Some(Duration::from_secs(9_000)));
        assert!(!panel.read_with(cx, |panel, _| panel.is_open()));
    }

    #[test]
    fn a_text_that_does_not_read_keeps_the_panel_open_and_the_task_as_it_was() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, Quantity::Estimate, &mut cx);
        type_in(&panel, "soon", cx);

        panel.update(cx, |panel, cx| panel.save(cx));

        assert_eq!(estimate(&board, cx), Some(Duration::from_secs(3_600)));
        assert!(panel.read_with(cx, |panel, _| panel.is_open() && panel.refused));
    }

    #[test]
    fn clearing_empties_the_points() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, Quantity::Points, &mut cx);

        panel.update(cx, |panel, cx| panel.clear(cx));

        let points = board.read_with(cx, |board, _| board.task("a").and_then(|task| task.points));
        assert_eq!(points, None);
    }
}
