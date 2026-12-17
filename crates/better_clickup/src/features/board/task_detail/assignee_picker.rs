//! The assignees of the Task the drawer or the sheet shows, as a chip that opens the members of
//! the List: picking one assigns the Task to them, or unassigns them when it was. The new set of
//! avatars fades in.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use clickup::{Task, User};
use gpui_kit::component::h_flex;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::{
    AnyElement, App, Entity, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, rgb,
};

use super::edit_target::EditTarget;
use super::property_chip::{chevron, property_chip};
use crate::components::{Avatar, AvatarStack};
use crate::features::board::state::{Board, Members};
use crate::features::board::task_edit::is_assigned;
use crate::features::board::task_parts::unassigned_mark;
use crate::format::assignee_names;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;

const AVATAR_SIDE: f32 = 22.;
const MENU_AVATAR_SIDE: f32 = 20.;
const MENU_MIN_WIDTH: f32 = 240.;
const MENU_MAX_HEIGHT: f32 = 320.;

#[derive(IntoElement)]
pub struct AssigneePicker {
    board: Entity<Board>,
    target: EditTarget,
    task: Task,
}

impl AssigneePicker {
    pub fn new(board: &Entity<Board>, task: &Task) -> Self {
        Self {
            board: board.clone(),
            target: EditTarget::task(board, &task.id),
            task: task.clone(),
        }
    }

    /// Sends the people picked to `target` rather than to the Task of the board.
    pub fn editing(mut self, target: EditTarget) -> Self {
        self.target = target;
        self
    }
}

impl RenderOnce for AssigneePicker {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let value = fade_in(
            div().child(value(&self.task.assignees)),
            ("task-assignees", assignees_key(&self.task.assignees)),
        );
        let Self {
            board,
            target,
            task,
        } = self;
        property_chip("task-assignee-picker")
            .pl(px(6.))
            .child(value)
            .child(chevron())
            .dropdown_menu(move |menu, _, cx| assignee_menu(menu, &board, &target, &task, cx))
    }
}

/// The avatars of the assignees and their names, or an empty seat.
fn value(assignees: &[User]) -> AnyElement {
    let names = div().min_w_0().truncate().child(assignee_names(assignees));
    let row = h_flex().items_center().gap(px(8.));
    if assignees.is_empty() {
        return row
            .child(unassigned_mark())
            .child(names.text_color(rgb(colors().muted)))
            .into_any_element();
    }
    row.child(AvatarStack::new(assignees, px(AVATAR_SIDE)))
        .child(names)
        .into_any_element()
}

/// Tells one set of assignees from another, so that a new set fades in.
fn assignees_key(assignees: &[User]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for user in assignees {
        user.id.hash(&mut hasher);
    }
    hasher.finish()
}

/// The people `task` can be assigned to, its assignees checked: they come first, then the
/// members of the List. Says so while the members load or when they could not. Picking one
/// changes `target`.
fn assignee_menu(
    menu: PopupMenu,
    board: &Entity<Board>,
    target: &EditTarget,
    task: &Task,
    cx: &App,
) -> PopupMenu {
    let menu = menu
        .min_w(px(MENU_MIN_WIDTH))
        .max_h(px(MENU_MAX_HEIGHT))
        .scrollable(true)
        .accessibility_label("Assignees");
    let members = board.read(cx).members();
    let others: Vec<&User> = match members {
        Some(Members::Loaded(members)) => members
            .iter()
            .filter(|member| !is_assigned(task, &member.id))
            .collect(),
        _ => Vec::new(),
    };
    let menu = task
        .assignees
        .iter()
        .chain(others)
        .fold(menu, |menu, user| {
            menu.item(person_item(target, user).checked(is_assigned(task, &user.id)))
        });
    match members {
        Some(Members::Loaded(_)) => menu,
        Some(Members::Failed) => menu.label("Could not load the members of this List"),
        Some(Members::Loading) | None => menu.label("Loading members\u{2026}"),
    }
}

/// The item of `user`: their avatar and name. Picking it assigns or unassigns them.
fn person_item(target: &EditTarget, user: &User) -> PopupMenuItem {
    let name: SharedString = user.username.clone().into();
    let shown = name.clone();
    let person = user.clone();
    let (target, picked) = (target.clone(), user.clone());
    PopupMenuItem::element(move |_, _| {
        h_flex()
            .items_center()
            .gap(px(8.))
            .child(Avatar::for_user(&person, px(MENU_AVATAR_SIDE)))
            .child(div().min_w_0().truncate().child(shown.clone()))
    })
    .accessibility_label(name)
    .on_click(move |_, _, cx| target.toggle_assignee(&picked, cx))
}
