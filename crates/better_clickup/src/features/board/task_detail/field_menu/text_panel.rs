//! The panel a text, number or money Custom Field is typed in: the name of the field over the field
//! to type in, what can be typed or that it does not read, and the button that clears it. Enter
//! saves and closes. A view of its own, kept while its opener shows. Not cached: it opens inside
//! cached views, see [`sized_panel`](super::super::popover_surface::sized_panel).

use clickup::{CustomField, FieldKind};
use gpui_kit::component::h_flex;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, Div, ElementId, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StyleRefinement, Styled as _,
    Subscription, Window, div, px, rgb,
};

use crate::components::{Button, ButtonKind, TextField, section_title};
use crate::features::board::field_edit::typed_text;
use crate::features::board::state::Board;
use crate::features::board::task_detail::popover_surface::{enter, surface};
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const PANEL_WIDTH: f32 = 300.;
const PADDING: f32 = 6.;
const TITLE_HEIGHT: f32 = 28.;
const FOOTER_HEIGHT: f32 = 40.;
const FIELD_HEIGHT: f32 = 40.;
const CLEAR_HEIGHT: f32 = 28.;
/// The edge of the panel, above and below.
const EDGES: f32 = 2.;
const PANEL_HEIGHT: f32 = EDGES + PADDING + TITLE_HEIGHT + FIELD_HEIGHT + FOOTER_HEIGHT + PADDING;

/// The Custom Field the panel sets, and the Task it belongs to.
struct Target {
    board: Entity<Board>,
    task_id: String,
    field_id: String,
}

/// What the footer says for a kind of field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Typing {
    #[default]
    Text,
    Number,
    Money,
}

impl Typing {
    fn of(kind: &FieldKind) -> Self {
        match kind {
            FieldKind::Number => Self::Number,
            FieldKind::Money { .. } => Self::Money,
            _ => Self::Text,
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Text => "Type something\u{2026}",
            Self::Number => "12",
            Self::Money => "1250.00",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Text => "Enter saves, nothing typed clears",
            Self::Number => "A number: 12, 3.5, -4",
            Self::Money => "An amount: 1250, 19.99",
        }
    }

    fn refusal(self) -> &'static str {
        match self {
            Self::Text => "",
            Self::Number => "Type a number, such as 12",
            Self::Money => "Type an amount, such as 19.99",
        }
    }
}

pub struct TextPanel {
    target: Option<Target>,
    open: bool,
    /// Tells one opening from the next, so that each plays its entrance.
    openings: u64,
    /// The name of the field, in upper case, over the field to type in.
    title: SharedString,
    typing: Typing,
    /// The field the value is typed in, made as the panel first opens: a board has many Tasks
    /// whose popover may never open.
    input: Option<Entity<InputState>>,
    /// Whether the Task held something in the field as the panel opened, which offers to clear it.
    had_value: bool,
    /// Whether Enter met a text that does not read, until the text changes.
    refused: bool,
    focus_handle: FocusHandle,
    _input_changed: Option<Subscription>,
}

impl TextPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            target: None,
            open: false,
            openings: 0,
            title: SharedString::default(),
            typing: Typing::default(),
            input: None,
            had_value: false,
            refused: false,
            focus_handle: cx.focus_handle(),
            _input_changed: None,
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

    /// Opens on the Custom Field `field_id` of the Task `task_id` of `board`, what it holds
    /// written in the field and selected, so that typing replaces it.
    pub fn open(
        &mut self,
        board: Entity<Board>,
        task_id: &str,
        field_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = board.read(cx).custom_field(task_id, field_id).cloned() else {
            return;
        };
        self.typing = Typing::of(&field.kind);
        self.title = field.name.to_uppercase().into();
        let current = typed_text(&field);
        let input = self.input_state(&field, window, cx);
        let placeholder = self.typing.placeholder();
        input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
            input.set_value(current.clone(), window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
        });
        self.had_value = field.value.is_some();
        self.refused = false;
        self.target = Some(Target {
            board,
            task_id: task_id.to_owned(),
            field_id: field_id.to_owned(),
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

    /// Sets the field to what was typed, and closes; stays open on a text that does not read,
    /// telling so.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        let typed = self
            .input
            .as_ref()
            .map(|input| input.read(cx).value().to_string())
            .unwrap_or_default();
        self.set(&typed, cx);
    }

    /// Clears the field, and closes.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set("", cx);
    }

    fn set(&mut self, typed: &str, cx: &mut Context<Self>) {
        let Some(Target {
            board,
            task_id,
            field_id,
        }) = &self.target
        else {
            return;
        };
        let read = board.update(cx, |board, cx| {
            board.type_field(task_id, field_id, typed, cx)
        });
        if read.is_err() {
            self.refused = true;
            cx.notify();
            return;
        }
        self.close(cx);
    }

    /// The field to type in, made the first time it is needed.
    fn input_state(
        &mut self,
        field: &CustomField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(input) = &self.input {
            return input.clone();
        }
        let placeholder = Typing::of(&field.kind).placeholder();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        self._input_changed = Some(cx.subscribe(&input, |panel, _, event, cx| match event {
            InputEvent::PressEnter { .. } => panel.save(cx),
            InputEvent::Change if panel.refused => {
                panel.refused = false;
                cx.notify();
            }
            _ => {}
        }));
        self.input = Some(input.clone());
        input
    }

    /// What can be typed, or that what was typed does not read, faded in as it changes, and the
    /// button that clears the field when the Task held something in it.
    fn footer(&self, cx: &mut Context<Self>) -> Div {
        let (key, text, color) = if self.refused {
            (1, self.typing.refusal(), colors().invalid)
        } else {
            (0, self.typing.hint(), colors().muted)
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
                ElementId::NamedInteger("field-text-note".into(), key),
            )))
            .when(self.had_value, |footer| {
                footer.child(
                    Button::new("field-text-clear", ButtonKind::Ghost, "Clear")
                        .hug()
                        .height(CLEAR_HEIGHT)
                        .on_click(cx.listener(|panel, _, _, cx| panel.clear(cx))),
                )
            })
    }
}

impl Render for TextPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = section_title(self.title.clone())
            .flex_none()
            .flex()
            .items_end()
            .h(px(TITLE_HEIGHT))
            .px(px(PADDING + 4.))
            .pb(px(6.))
            .truncate();
        let input = self.input.as_ref().map(|input| {
            div()
                .flex_none()
                .px(px(PADDING))
                .child(TextField::new("field-text-input", input).invalid(self.refused))
        });
        let surface = surface()
            .track_focus(&self.focus_handle)
            .pt(px(PADDING))
            .child(title)
            .children(input)
            .child(self.footer(cx));
        enter(surface, "field-text-enter", self.openings)
    }
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, FieldValue};
    use gpui_kit::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::loaded_board;

    /// A board of one Task, `a`, with a number field "size" at 8.
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        // The field reads the theme gpui-kit installs.
        cx.update(gpui_kit::init);
        let mut a = task("a", "to do", 0.);
        a.custom_fields = vec![CustomField {
            id: "size".to_owned(),
            name: "Size".to_owned(),
            kind: FieldKind::Number,
            value: Some(FieldValue::Number(8.)),
        }];
        loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![a],
            },
        )
    }

    fn open_panel<'a>(
        board: &Entity<Board>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<TextPanel>, &'a mut VisualTestContext) {
        let (panel, cx) = cx.add_window_view(|_, cx| TextPanel::new(cx));
        panel.update_in(cx, |panel, window, cx| {
            panel.open(board.clone(), "a", "size", window, cx);
        });
        (panel, cx)
    }

    fn type_in(panel: &Entity<TextPanel>, text: &str, cx: &mut VisualTestContext) {
        panel.update_in(cx, |panel, window, cx| {
            if let Some(input) = panel.input.clone() {
                input.update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
            }
        });
    }

    fn size(board: &Entity<Board>, cx: &VisualTestContext) -> Option<FieldValue> {
        board.read_with(cx, |board, _| {
            board
                .custom_field("a", "size")
                .and_then(|field| field.value.clone())
        })
    }

    #[test]
    fn the_field_opens_on_what_the_task_holds() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        let shown = panel.read_with(cx, |panel, cx| {
            panel.input.as_ref().map(|input| input.read(cx).value())
        });

        assert_eq!(shown.as_deref(), Some("8"));
    }

    // The board of these tests sends its changes to a ClickUp that refuses them at once, and
    // parking runs that answer: what a save does is read on the board before.
    #[test]
    fn saving_sets_the_number_typed_and_closes() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);
        type_in(&panel, "13", cx);

        panel.update(cx, |panel, cx| panel.save(cx));

        assert_eq!(size(&board, cx), Some(FieldValue::Number(13.)));
        assert!(!panel.read_with(cx, |panel, _| panel.is_open()));
    }

    #[test]
    fn words_in_a_number_field_keep_the_panel_open_and_the_field_as_it_was() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);
        type_in(&panel, "lots", cx);

        panel.update(cx, |panel, cx| panel.save(cx));

        assert_eq!(size(&board, cx), Some(FieldValue::Number(8.)));
        assert!(panel.read_with(cx, |panel, _| panel.is_open() && panel.refused));
    }
}
