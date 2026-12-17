//! The parts of the sheet for a new Task: the scrim behind it, its top bar, the fields of the name
//! and the description, and the footer with the button that creates the Task.

use gpui_kit::component::h_flex;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, Entity, FontWeight, Hsla, InteractiveElement as _, ParentElement as _, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, div, px, relative, rgb,
};

use super::view::NewTaskSheet;
use crate::components::{Button, ButtonKind, CloseButton, KeyCap};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE, Typography as _};

/// How much the scrim darkens what the window shows, as it does behind the sheet of a Task.
const SCRIM_OPACITY: f32 = 0.32;
const CLOSE_SIDE: f32 = 36.;
const CLOSE_ICON_SIZE: f32 = 16.;
const NAME_SIZE: f32 = 24.;
/// The line of the name, and the field around it: gpui-kit sizes both for its own text.
const NAME_LINE_HEIGHT: f32 = 32.;
const DESCRIPTION_SIZE: f32 = 14.;
const DESCRIPTION_LINE_HEIGHT: f32 = 1.6;
const BUTTON_HEIGHT: f32 = 36.;
/// How faded the button that creates the Task is while it has no name.
const IDLE_CREATE_OPACITY: f32 = 0.45;

/// The ink that dims the window, as far in as `progress`. A click on it closes the sheet. It takes
/// the pointer only while the sheet is `open`, not as it leaves.
pub(super) fn scrim(sheet: &Entity<NewTaskSheet>, open: bool, progress: f32) -> Stateful<Div> {
    let shadow: Hsla = rgb(colors().shadow).into();
    let sheet = sheet.clone();
    div()
        .id("new-task-scrim")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(shadow.opacity(SCRIM_OPACITY * progress))
        .when(open, |scrim| {
            scrim.occlude().on_click(move |_, window, cx| {
                sheet.update(cx, |sheet, cx| sheet.close(window, cx));
            })
        })
}

/// "New task in <List>", and the button that closes the sheet.
pub(super) fn top_bar(list_name: SharedString, sheet: &Entity<NewTaskSheet>) -> Div {
    let sheet = sheet.clone();
    let close = CloseButton::new("new-task-close", px(CLOSE_SIDE), px(CLOSE_ICON_SIZE))
        .on_click(move |_, window, cx| sheet.update(cx, |sheet, cx| sheet.close(window, cx)));
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .pt(px(14.))
        .pr(px(14.))
        .pl(px(28.))
        .child(
            div()
                .flex_none()
                .display_font()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(TEXT_SIZE))
                .child("New task"),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(rgb(colors().muted))
                .child(format!("in {list_name}")),
        )
        .child(div().flex_1())
        .child(close)
}

/// The name of the Task, as large as the title of its sheet.
pub(super) fn name_field(name: &Entity<InputState>) -> Input {
    Input::new(name)
        .appearance(false)
        .aria_label("Task name")
        .p_0()
        .h(px(NAME_LINE_HEIGHT))
        .text_size(px(NAME_SIZE))
        .line_height(px(NAME_LINE_HEIGHT))
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(colors().ink))
}

/// The description of the Task, which grows with what is written.
pub(super) fn description_field(description: &Entity<TextareaState>) -> Textarea {
    Textarea::new(description)
        .appearance(false)
        .aria_label("Description")
        .p_0()
        .text_size(px(DESCRIPTION_SIZE))
        .line_height(relative(DESCRIPTION_LINE_HEIGHT))
        .text_color(rgb(colors().text_strong))
}

/// The hint of the shortcut that creates the Task, and the buttons that cancel and create it.
/// The button that creates it fades while the Task has no name, as far as `ready` says.
pub(super) fn footer(shortcut: &'static str, ready: f32, sheet: &Entity<NewTaskSheet>) -> Div {
    let hint = h_flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(KeyCap::new(shortcut).outlined())
        .child("to create");
    let cancel_sheet = sheet.clone();
    let cancel = Button::new("new-task-cancel", ButtonKind::Ghost, "Cancel")
        .hug()
        .height(BUTTON_HEIGHT)
        .on_click(move |_, window, cx| {
            cancel_sheet.update(cx, |sheet, cx| sheet.close(window, cx));
        });
    let create_sheet = sheet.clone();
    let create = Button::new("new-task-create", ButtonKind::Accent, "Create task")
        .hug()
        .height(BUTTON_HEIGHT)
        .on_click(move |_, window, cx| {
            create_sheet.update(cx, |sheet, cx| sheet.create(window, cx));
        });
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .px(px(20.))
        .py(px(12.))
        .border_t_1()
        .border_color(rgb(colors().border))
        .child(hint)
        .child(div().flex_1())
        .child(cancel)
        .child(
            div()
                .opacity(IDLE_CREATE_OPACITY + (1. - IDLE_CREATE_OPACITY) * ready)
                .child(create),
        )
}

/// The shortcut of the platform that creates the Task, as a key cap shows it.
pub(super) fn create_shortcut(cx: &App) -> &'static str {
    if cx.platform_info().is_mac() {
        "\u{2318}\u{21b5}"
    } else {
        "Ctrl \u{21b5}"
    }
}
