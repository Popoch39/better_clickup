//! The bar of quick actions a card floats at the end of its name while it is under the pointer:
//! mark the Task done, add a Subtask, rename it, and a menu of the rest. It eases in and out with
//! the pointer, and stays while its menu is open. A press on it is not a press on the card.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::h_flex;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    Anchor, App, ElementId, Entity, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px, rgb,
};

use super::card::NAME_LINE;
use super::card_field::{CardEdit, CardField};
use super::card_menu::{MenuTarget, card_menu};
use super::state::Board;
use crate::components::HoverSurface;
use crate::theme::metrics::{RADIUS_ROW, popover_shadow};
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

/// The square of each button, and its icon.
const BUTTON_SIDE: f32 = 24.;
const ICON_SIZE: f32 = 14.;
/// The room around the buttons, inside the edge of the bar.
const BAR_PADDING: f32 = 2.;
/// The rounding of the fill of a button, a step inside that of the bar.
const BUTTON_RADIUS: f32 = RADIUS_ROW - BAR_PADDING;
/// How far the bar slides in from the right as it appears.
const SLIDE: f32 = 4.;

/// What the bar of one card acts on.
pub struct CardActionsTarget {
    pub board: Entity<Board>,
    /// The field the card opens to rename its Task or to name a new Subtask.
    pub field: Entity<CardField>,
}

#[derive(IntoElement)]
pub struct CardActions {
    id: ElementId,
    target: MenuTarget,
    field: Entity<CardField>,
    /// Whether the Task is at a Status that counts as done, which the check shows.
    done: bool,
    /// Whether the card is under the pointer.
    shown: bool,
    /// How far from the right of the name the bar ends.
    right: f32,
}

impl CardActions {
    /// The bar of the card `card` of the Task `task_id`, which ClickUp shows as `shown_id`.
    pub fn new(
        card: &ElementId,
        task_id: &SharedString,
        shown_id: SharedString,
        target: &CardActionsTarget,
    ) -> Self {
        Self {
            id: ElementId::NamedChild(card.clone().into(), "actions".into()),
            target: MenuTarget {
                board: target.board.clone(),
                task_id: task_id.clone(),
                shown_id,
            },
            field: target.field.clone(),
            done: false,
            shown: false,
            right: 0.,
        }
    }

    /// Shows the check of a Task that is done.
    pub fn done(mut self, done: bool) -> Self {
        self.done = done;
        self
    }

    /// Shows the bar while the card is under the pointer.
    pub fn shown(mut self, shown: bool) -> Self {
        self.shown = shown;
        self
    }

    /// Ends the bar `right` from the right of the name, which a negative value takes past it.
    pub fn right(mut self, right: f32) -> Self {
        self.right = right;
        self
    }

    /// The check, which marks the Task done, or not done when it is.
    fn check_button(&self) -> HoverSurface {
        let (board, task_id) = (self.target.board.clone(), self.target.task_id.clone());
        let (label, color) = if self.done {
            ("Mark not done", colors().success)
        } else {
            ("Mark done", colors().text_secondary)
        };
        action_button(
            &self.id,
            &self.target.task_id,
            "check",
            IconName::Check,
            label,
        )
        .foreground(rgb(color))
        .on_click(move |_, _, cx| {
            board.update(cx, |board, cx| board.toggle_done(&task_id, cx));
        })
    }

    /// A button that opens the field of the card for `edit`.
    fn edit_button(&self, edit: CardEdit) -> HoverSurface {
        let (name, icon, label) = match edit {
            CardEdit::Subtask => ("subtask", IconName::CirclePlus, "Add subtask"),
            CardEdit::Rename => ("rename", IconName::Pencil, "Rename"),
        };
        let (field, task_id) = (self.field.clone(), self.target.task_id.clone());
        action_button(&self.id, &task_id, name, icon, label).on_click(move |_, window, cx| {
            field.update(cx, |field, cx| field.open(&task_id, edit, window, cx));
        })
    }

    /// The button that opens the menu of the rest, which keeps the bar while it is open.
    fn more_button(&self, menu_open: Entity<bool>) -> impl IntoElement {
        let target = self.target.clone();
        action_button(
            &self.id,
            &target.task_id,
            "more",
            IconName::Ellipsis,
            "More",
        )
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| card_menu(menu, &target))
        .on_open_change(move |open, _, cx| {
            menu_open.update(cx, |menu_open, cx| {
                if *menu_open != *open {
                    *menu_open = *open;
                    cx.notify();
                }
            });
        })
    }
}

impl RenderOnce for CardActions {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let menu_open = window.use_keyed_state((self.id.clone(), "menu-open"), cx, |_, _| false);
        let target = self.shown || *menu_open.read(cx);
        let presence = ease_control(
            (self.id.clone(), "presence"),
            f32::from(u8::from(target)),
            window,
            cx,
        );
        // Gone once it has faded out: the cards not under the pointer draw no bar.
        if !target && presence <= 0. {
            return div().into_any_element();
        }
        h_flex()
            .absolute()
            .top(px(-(BUTTON_SIDE + 2. * BAR_PADDING - NAME_LINE) / 2.))
            .right(px(self.right - SLIDE * (1. - presence)))
            .gap(px(1.))
            .p(px(BAR_PADDING))
            .rounded(px(RADIUS_ROW))
            .border_1()
            .border_color(rgb(colors().border))
            .bg(rgb(colors().surface))
            .shadow(popover_shadow(presence))
            .opacity(presence)
            // A press on the bar is not a press on its card, which would open or drag it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.check_button())
            .child(self.edit_button(CardEdit::Subtask))
            .child(self.edit_button(CardEdit::Rename))
            .child(self.more_button(menu_open))
            .into_any_element()
    }
}

/// A square button of the bar `bar` of the Task `task_id`, named `name` among those of the
/// bar, showing `icon` and telling `label` under the pointer.
fn action_button(
    bar: &ElementId,
    task_id: &str,
    name: &'static str,
    icon: IconName,
    label: &'static str,
) -> HoverSurface {
    let muted: Hsla = rgb(colors().text_secondary).into();
    let selector = format!("card-{name}-{task_id}");
    HoverSurface::new(
        ElementId::NamedChild(bar.clone().into(), name.into()),
        px(BUTTON_RADIUS),
    )
    .debug_selector(move || selector)
    .foreground(muted)
    .flex()
    .flex_none()
    .items_center()
    .justify_center()
    .size(px(BUTTON_SIDE))
    .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
    .child(Icon::new(icon).size(px(ICON_SIZE)))
}
