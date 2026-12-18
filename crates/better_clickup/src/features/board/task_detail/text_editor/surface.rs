//! The frame around a text that edits in place: a soft fill eases in under the pointer, and the
//! frame turns white, with an accent edge and glow, while the text is a field. Each change eases,
//! and the text keeps its place as it turns into a field.

use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, ElementId, Entity, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    Stateful, StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};

use super::editor::{CancelTextEdit, KEY_CONTEXT, TaskText, TaskTextEditor};
use crate::components::{KeyCap, PointerState, focus_glow};
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// How the text rests, while the pointer is away and it is not edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextLook {
    /// On the surface, as the title of a section.
    Plain,
    /// In a sunken well.
    Well,
}

/// What the frame eases towards.
struct Frame {
    fill: Hsla,
    edge: Hsla,
    glow: f32,
}

impl Frame {
    fn target(look: TextLook, hovered: bool, editing: bool) -> Self {
        let color = |hex: u32| -> Hsla { rgb(hex).into() };
        if editing {
            return Self {
                fill: color(colors().surface),
                edge: color(colors().accent),
                glow: 1.,
            };
        }
        // Transparent as the colours they ease to, so that only their opacity eases.
        let (rest, hover) = match look {
            TextLook::Plain => (color(colors().hover).opacity(0.), color(colors().hover)),
            TextLook::Well => (color(colors().well), color(colors().well)),
        };
        let edge = match look {
            TextLook::Plain => color(colors().accent).opacity(0.),
            TextLook::Well => color(colors().border),
        };
        Self {
            fill: if hovered { hover } else { rest },
            edge: if hovered { edge } else { edge.opacity(0.) },
            glow: 0.,
        }
    }
}

/// The frame of the text `id`, as the pointer and the edit leave it: the caller pads it and
/// fills it with the text or its field.
pub(super) fn edit_frame(
    id: &ElementId,
    look: TextLook,
    editing: bool,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let pointer = PointerState::track(id, window, cx);
    let target = Frame::target(look, pointer.hovered(cx), editing);
    let fill = ease_control((id.clone(), "fill"), target.fill, window, cx);
    let edge = ease_control((id.clone(), "edge"), target.edge, window, cx);
    let glow = ease_control((id.clone(), "glow"), target.glow, window, cx);
    pointer
        .attach(div().id(id.clone()))
        .relative()
        .rounded(px(RADIUS_CONTROL))
        .border_1()
        .border_color(edge)
        .bg(fill)
        .when(glow > 0., |frame| {
            frame.child(focus_glow(glow, RADIUS_CONTROL))
        })
}

/// `frame` while `text` is typed in it: Escape gives the edit up, and a press outside it saves
/// it.
pub(super) fn editing_frame(
    frame: Stateful<Div>,
    editor: &Entity<TaskTextEditor>,
    text: TaskText,
) -> Stateful<Div> {
    let (cancelling, saving) = (editor.clone(), editor.clone());
    frame
        .key_context(KEY_CONTEXT)
        .on_action(move |_: &CancelTextEdit, _, cx| {
            cancelling.update(cx, |editor, cx| editor.cancel(cx));
        })
        .on_mouse_down_out(move |_, _, cx| {
            saving.update(cx, |editor, cx| editor.save(text, cx));
        })
}

/// `frame` while it shows `text` of the Task `task_id`: a click turns it into its field.
pub(super) fn resting_frame(
    frame: Stateful<Div>,
    editor: &Entity<TaskTextEditor>,
    task_id: &str,
    text: TaskText,
) -> Stateful<Div> {
    let editor = editor.clone();
    let task_id = task_id.to_owned();
    frame.cursor_text().on_click(move |_, window, cx| {
        editor.update(cx, |editor, cx| editor.edit(&task_id, text, window, cx));
    })
}

/// The keys that save and give up an edit of the description.
pub(super) fn description_hint(cx: &App) -> impl IntoElement {
    let save = if cx.platform_info().is_mac() {
        "\u{2318}\u{21b5}"
    } else {
        "Ctrl \u{21b5}"
    };
    h_flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(KeyCap::new(save).outlined())
        .child("to save")
        .child(div().w(px(6.)))
        .child(KeyCap::new("Esc").outlined())
        .child("to cancel")
}
