//! The sections under the properties of the sheet: the description, the Subtasks and the
//! Checklists on the left, the Comments on the right, each under a small title.

use clickup::{SubtaskProgress, Task};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    App, Div, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Styled as _, Window, div, px, rgb,
};

use crate::components::{Button, ButtonKind, ProgressBar};
use crate::features::board::state::Board;
use crate::features::board::task_detail::{
    ChecklistList, CommentComposer, EditableDescription, SubtaskList, TaskText, TaskTextEditor,
};
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const SUBTASK_BAR_WIDTH: f32 = 64.;
/// The height of the title row of the description, as tall as its Edit button.
const EDIT_BUTTON_HEIGHT: f32 = 30.;
/// Names the composer to the tests that write in it.
pub(super) const COMPOSER_SELECTOR: &str = "task-sheet-composer";

/// The room between two sections.
pub(super) const SECTION_GAP: f32 = 26.;

/// The small title over a section.
pub(super) fn heading(title: &'static str) -> Div {
    div()
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(colors().muted))
        .child(title)
}

/// The `description` of the Task `task_id` under its title, with an Edit button that turns it
/// into a field on `editor`. The button fades away while the description is `editing`.
#[derive(IntoElement)]
pub(super) struct DescriptionSection {
    editor: Entity<TaskTextEditor>,
    task_id: String,
    description: EditableDescription,
    editing: bool,
}

pub(super) fn description_section(
    editor: &Entity<TaskTextEditor>,
    task_id: &str,
    description: EditableDescription,
    editing: bool,
) -> DescriptionSection {
    DescriptionSection {
        editor: editor.clone(),
        task_id: task_id.to_owned(),
        description,
        editing,
    }
}

impl RenderOnce for DescriptionSection {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = ease_control(
            "task-description-edit",
            if self.editing { 0. } else { 1. },
            window,
            cx,
        );
        let (editor, task_id) = (self.editor.clone(), self.task_id.clone());
        let edit = Button::new("task-description-edit", ButtonKind::Ghost, "Edit")
            .hug()
            .height(EDIT_BUTTON_HEIGHT)
            .on_click(move |_, window, cx| {
                editor.update(cx, |editor, cx| {
                    editor.edit(&task_id, TaskText::Description, window, cx);
                });
            });
        let title_row = h_flex()
            .h(px(EDIT_BUTTON_HEIGHT))
            .items_center()
            .child(heading("Description").flex_1())
            .child(div().opacity(shown).child(edit));
        v_flex()
            .gap(px(6.))
            .child(title_row)
            .child(self.description)
    }
}

/// How many Subtasks of `task` are done, as a bar and in numbers, over the list of them, which
/// open on `board`; nothing for a Task without any.
pub(super) fn subtasks_section(task: &Task, board: &Entity<Board>) -> Option<Div> {
    let list = SubtaskList::of(&task.subtask_list, board);
    if task.subtasks.total == 0 && list.is_none() {
        return None;
    }
    let summary = subtasks_summary(task.subtasks);
    Some(v_flex().gap(px(10.)).child(summary).children(list))
}

/// The Checklists of `task`, each under its name, whose items tick off on `board`; nothing for
/// a Task without any.
pub(super) fn checklists_section(task: &Task, board: &Entity<Board>) -> Option<ChecklistList> {
    ChecklistList::of(task, board)
}

/// The title of the Subtasks, and how many are done as a bar and in numbers.
fn subtasks_summary(subtasks: SubtaskProgress) -> Div {
    let count = div()
        .data_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(SMALL_TEXT_SIZE))
        .child(format!("{} of {}", subtasks.done, subtasks.total));
    h_flex()
        .items_center()
        .gap(px(10.))
        .child(heading("Subtasks").flex_1())
        .child(ProgressBar::new(subtasks.done, subtasks.total).w(px(SUBTASK_BAR_WIDTH)))
        .child(count)
}

/// The right pane of the sheet: the Comments of the Task, which scroll in the room left between
/// its title and the composer, and the composer, which stays at the bottom.
pub(super) fn activity_section(comments: Div, composer: &Entity<CommentComposer>) -> Div {
    v_flex()
        .relative()
        .min_h_0()
        .gap(px(14.))
        .pt(px(26.))
        .pb(px(20.))
        .pl(px(24.))
        .pr(px(20.))
        .border_l_1()
        .border_color(rgb(colors().border_soft))
        .child(heading("Activity").flex_none())
        .child(comments.flex_grow(1.).flex_shrink(1.))
        .child(
            div()
                .flex_none()
                .debug_selector(|| COMPOSER_SELECTOR.to_owned())
                .child(composer.clone()),
        )
}
