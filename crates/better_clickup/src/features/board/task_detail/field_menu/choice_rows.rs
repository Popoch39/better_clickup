//! What the panel of the menu of the options of a Custom Field shows, top to bottom: the search
//! field, then the options, each a badge in its colour as ClickUp shows them. The highlighted row
//! is tinted, the tint easing from one row to the next as the arrows or the pointer move it; an
//! option the Task holds wears a check, which eases in as it is picked. Past its height the list
//! scrolls, and follows the highlight as the arrows move it.

use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, Context, Div, ElementId, Entity, Hsla, InteractiveElement as _, IntoElement as _,
    ParentElement as _, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, rgb,
};

use super::choice_panel::ChoicePanel;
use super::choices::{ShownChoice, ShownChoices};
use crate::components::{KeyCap, TextField};
use crate::features::board::task_detail::field_value::choice_badge;
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::{HIGHLIGHT, ease_control, eased};
use crate::theme::palette::colors;

pub const PANEL_WIDTH: f32 = 280.;
const PADDING: f32 = 6.;
const SEARCH_HEIGHT: f32 = 40.;
const ROW_HEIGHT: f32 = 36.;
/// A line in place of the rows, when no option matches.
const NOTE_HEIGHT: f32 = 36.;
/// Past this height the list scrolls.
const MAX_LIST_HEIGHT: f32 = 320.;
/// The edge of the panel, above and below.
const EDGES: f32 = 2.;
const CHECK_SIZE: f32 = 14.;
/// The box the Enter hint of a row is centred in.
const HINT_BOX: f32 = 22.;

/// How high the list is: its rows, or the note in their place, and the space around them, up to
/// the height past which it scrolls.
fn list_height(shown: &ShownChoices) -> f32 {
    let content = if shown.len() == 0 {
        NOTE_HEIGHT
    } else {
        shown.len() as f32 * ROW_HEIGHT
    };
    (PADDING + content + PADDING).min(MAX_LIST_HEIGHT)
}

/// How high the panel is for what it lists: the panel fills the box its layout gives it, rather
/// than set its height from its content.
pub fn panel_height(shown: &ShownChoices) -> f32 {
    EDGES + PADDING + SEARCH_HEIGHT + list_height(shown)
}

/// Scrolls the list just enough to show the option listed at `index`.
pub(super) fn show_choice(index: usize, scroll: &ScrollHandle) {
    scroll.scroll_to_item(index);
}

/// The field the query is typed in.
pub(super) fn search_row(query: &Entity<InputState>) -> Div {
    div()
        .flex_none()
        .px(px(PADDING))
        .pt(px(PADDING))
        .child(TextField::new("field-menu-search", query))
}

/// The options, the one at `highlighted` tinted, or that none matches the query.
pub(super) fn choice_list(
    shown: &ShownChoices,
    highlighted: usize,
    scroll: &ScrollHandle,
    window: &mut Window,
    cx: &mut Context<ChoicePanel>,
) -> Stateful<Div> {
    let list = div()
        .id("field-menu-choices")
        .flex_none()
        .h(px(list_height(shown)))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .p(px(PADDING));
    if shown.len() == 0 {
        return list.child(note(no_match(shown)));
    }
    list.children(shown.choices().iter().enumerate().map(|(index, shown)| {
        ChoiceRow {
            shown,
            index,
            highlighted: index == highlighted,
        }
        .render(window, cx)
    }))
}

/// That no option has the name typed, or that the field has none.
fn no_match(shown: &ShownChoices) -> SharedString {
    if shown.query().is_empty() {
        "This field has no options".into()
    } else {
        format!("No option matches \u{201c}{}\u{201d}", shown.query()).into()
    }
}

/// A line of muted words in place of rows.
fn note(text: SharedString) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(NOTE_HEIGHT))
        .px(px(10.))
        .text_color(rgb(colors().muted))
        .child(div().min_w_0().truncate().child(text))
}

/// The row of an option: its badge, the check of an option the Task holds, and the Enter hint
/// while it is highlighted. The pointer moving over it highlights it, and a click picks it.
struct ChoiceRow<'a> {
    shown: &'a ShownChoice,
    index: usize,
    highlighted: bool,
}

impl ChoiceRow<'_> {
    fn render(self, window: &mut Window, cx: &mut Context<ChoicePanel>) -> AnyElement {
        let id = ElementId::Name(SharedString::from(format!(
            "field-choice-{}",
            self.shown.choice.id
        )));
        let tint: Hsla = rgb(colors().hover).into();
        // Transparent as the tint itself, so that only its opacity eases.
        let fill_target = if self.highlighted {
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
        let hint = transition(
            (id.clone(), "hint"),
            if self.highlighted { 1. } else { 0. },
            eased(HIGHLIGHT),
            window,
            cx,
        );
        let check = ease_control(
            (id.clone(), "check"),
            if self.shown.picked { 1. } else { 0. },
            window,
            cx,
        );
        let index = self.index;
        h_flex()
            .id(id)
            .flex_none()
            .h(px(ROW_HEIGHT))
            .gap(px(10.))
            .px(px(8.))
            .rounded(px(RADIUS_ROW))
            .bg(fill)
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |panel, _, _, cx| panel.highlight(index, cx)))
            .on_click(cx.listener(move |panel, _, _, cx| panel.pick_at(index, cx)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(choice_badge(&self.shown.choice)),
            )
            .child(check_mark(check))
            .child(enter_hint(hint))
            .into_any_element()
    }
}

/// The check of an option the Task holds, as visible as `shown` from 0 to 1.
fn check_mark(shown: f32) -> Div {
    div().flex_none().opacity(shown).child(
        Icon::new(IconName::Check)
            .size(px(CHECK_SIZE))
            .text_color(rgb(colors().accent)),
    )
}

/// The key that picks the highlighted option, as visible as `shown` from 0 to 1.
fn enter_hint(shown: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .justify_center()
        .w(px(HINT_BOX))
        .opacity(shown)
        .child(KeyCap::new("\u{21b5}").outlined())
}
