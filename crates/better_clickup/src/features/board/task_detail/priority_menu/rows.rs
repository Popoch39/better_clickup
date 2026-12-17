//! What the panel of the priority menu shows, top to bottom: the search field, the title of the
//! levels, and a row per choice the query keeps. The highlighted row is tinted, and the tint eases
//! from one row to the next as the arrows or the pointer move it.

use clickup::Priority;
use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Stateful, StatefulInteractiveElement as _, Styled as _,
    Window, div, px, rgb,
};

use super::choices::Choice;
use super::keys::shortcut_label;
use super::panel::PriorityPanel;
use crate::app::PriorityFlag;
use crate::components::{TextField, section_title};
use crate::features::board::task_parts::priority_color;
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::{HIGHLIGHT, ease_control, eased};
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

pub const PANEL_WIDTH: f32 = 232.;
const PADDING: f32 = 6.;
const SEARCH_HEIGHT: f32 = 40.;
const TITLE_HEIGHT: f32 = 28.;
const ROW_HEIGHT: f32 = 32.;
const ROW_GAP: f32 = 2.;
/// Every choice shown, so that the panel keeps its size as the query narrows them: the panel fills
/// the box its layout gives it, rather than set its height from its content.
const CHOICES: f32 = Choice::ALL.len() as f32;
/// The edge of the panel, above and below.
const EDGES: f32 = 2.;
pub const PANEL_HEIGHT: f32 = PADDING
    + SEARCH_HEIGHT
    + TITLE_HEIGHT
    + CHOICES * ROW_HEIGHT
    + (CHOICES - 1.) * ROW_GAP
    + PADDING
    + EDGES;
const ICON_SIZE: f32 = 15.;
const CHECK_SIZE: f32 = 14.;

/// What the rows show, read once per render.
pub(super) struct RowsState<'a> {
    pub shown: &'a [Choice],
    pub highlighted: usize,
    pub current: Option<Priority>,
    /// Whether the shortcuts read ⌘ rather than Ctrl.
    pub mac: bool,
}

/// The field the query is typed in.
pub(super) fn search_row(query: &Entity<InputState>) -> Div {
    div()
        .flex_none()
        .px(px(PADDING))
        .pt(px(PADDING))
        .child(TextField::new("priority-menu-search", query))
}

/// The title over the levels.
pub(super) fn title() -> Div {
    section_title("PRIORITY")
        .flex_none()
        .flex()
        .items_end()
        .h(px(TITLE_HEIGHT))
        .px(px(PADDING + 10.))
        .pb(px(6.))
}

/// A row per choice shown, or that the query keeps none.
pub(super) fn choice_rows(
    state: &RowsState,
    window: &mut Window,
    cx: &mut Context<PriorityPanel>,
) -> Div {
    let rows = v_flex().flex_1().px(px(PADDING)).gap(px(ROW_GAP));
    if state.shown.is_empty() {
        return rows.child(no_match());
    }
    rows.children(
        state
            .shown
            .iter()
            .enumerate()
            .map(|(index, choice)| choice_row(*choice, index, state, window, cx)),
    )
}

/// That nothing has the name typed.
fn no_match() -> Div {
    div()
        .px(px(10.))
        .py(px(8.))
        .text_color(rgb(colors().muted))
        .child("No matching priority")
}

/// The row of `choice`, the `index`th shown: its flag, its name, a check when the Task has it,
/// and its shortcut. The pointer moving over it highlights it, and a click picks it.
fn choice_row(
    choice: Choice,
    index: usize,
    state: &RowsState,
    window: &mut Window,
    cx: &mut Context<PriorityPanel>,
) -> Stateful<Div> {
    // Keyed by choice: the tint follows the row as the query moves it.
    let id = ElementId::NamedInteger("priority-choice".into(), u64::from(choice.digit()));
    let tint: Hsla = rgb(colors().hover).into();
    // Transparent as the tint itself, so that only its opacity eases.
    let fill_target = if index == state.highlighted {
        tint
    } else {
        tint.opacity(0.)
    };
    let fill = transition(
        (id.clone(), "fill"),
        fill_target,
        eased(HIGHLIGHT),
        window,
        cx,
    );
    let current = choice.is_current(state.current);
    let check = ease_control(
        (id.clone(), "check"),
        f32::from(u8::from(current)),
        window,
        cx,
    );
    h_flex()
        .id(id)
        .flex_none()
        .h(px(ROW_HEIGHT))
        .gap(px(10.))
        .px(px(10.))
        .rounded(px(RADIUS_ROW))
        .bg(fill)
        .cursor_pointer()
        .on_mouse_move(cx.listener(move |panel, _, _, cx| panel.highlight(index, cx)))
        .on_click(cx.listener(move |panel, _, _, cx| panel.pick_at(index, cx)))
        .child(choice_icon(choice))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(choice.label()),
        )
        .child(check_mark(check))
        .child(
            div()
                .flex_none()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(colors().muted))
                .child(shortcut_label(choice, state.mac)),
        )
}

/// The flag of a level in its colour, or the sign of clearing it.
fn choice_icon(choice: Choice) -> AnyElement {
    match choice {
        Choice::Level(priority) => Icon::new(PriorityFlag::Filled)
            .size(px(ICON_SIZE))
            .text_color(rgb(priority_color(priority)))
            .into_any_element(),
        Choice::Clear => Icon::new(IconName::Ban)
            .size(px(ICON_SIZE))
            .text_color(rgb(colors().text_secondary))
            .into_any_element(),
    }
}

/// The check of the choice the Task has, as visible as `shown` from 0 to 1.
fn check_mark(shown: f32) -> Div {
    div().flex_none().opacity(shown).child(
        Icon::new(IconName::Check)
            .size(px(CHECK_SIZE))
            .text_color(rgb(colors().accent)),
    )
}
