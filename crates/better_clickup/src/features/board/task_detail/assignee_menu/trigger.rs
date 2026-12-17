//! What opens the assignee menu from a card or a List row: the avatars of the assignees, or the
//! empty seat of a Task assigned to nobody. A pill fills in behind them under the pointer and stays
//! filled while the menu is open, the rings of the avatars taking its colour; it draws in under a
//! press.

use clickup::User;
use gpui_kit::component::Selectable;
use gpui_kit::{
    AnyElement, App, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, RenderOnce, Styled as _, Window, div, px, relative, rgb,
};

use crate::components::{AvatarStack, PointerState};
use crate::features::board::task_parts::{small_unassigned_mark, unassigned_mark};
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

/// The avatars of a card, and how many it shows before it counts the others.
const CARD_AVATAR_SIDE: f32 = 24.;
/// The avatars of a row of the List view.
const ROW_AVATAR_SIDE: f32 = 20.;
const MAX_AVATARS: usize = 3;
/// The room around the avatars, which the pill fills without moving them.
const PADDING: f32 = 3.;
/// How far the pill draws in on each side under a press, as a share of its size: a small control
/// presses deeper than a button.
const PRESS_INSET: f32 = 0.04;

#[derive(IntoElement)]
pub struct AssigneeTrigger {
    id: ElementId,
    assignees: Vec<User>,
    side: f32,
    /// Whether the empty seat is the small one of a row.
    small_seat: bool,
    /// The colour of what the avatars lie on, which their rings take away from the pointer.
    ring: Hsla,
    /// Whether its menu is open.
    open: bool,
}

impl AssigneeTrigger {
    /// The avatars of `assignees` as a card shows them, on its surface.
    pub fn card(id: impl Into<ElementId>, assignees: &[User]) -> Self {
        Self {
            id: id.into(),
            assignees: assignees.to_vec(),
            side: CARD_AVATAR_SIDE,
            small_seat: false,
            ring: rgb(colors().surface).into(),
            open: false,
        }
    }

    /// The avatars of `assignees` as a row of the List view shows them, ringed in `ring`, the
    /// fill of the row.
    pub fn row(id: impl Into<ElementId>, assignees: &[User], ring: Hsla) -> Self {
        Self {
            id: id.into(),
            assignees: assignees.to_vec(),
            side: ROW_AVATAR_SIDE,
            small_seat: true,
            ring,
            open: false,
        }
    }

    /// The first avatars and how many more, ringed in `ring`, or the empty seat.
    fn marks(&self, ring: Hsla) -> AnyElement {
        match (self.assignees.is_empty(), self.small_seat) {
            (true, true) => small_unassigned_mark().into_any_element(),
            (true, false) => unassigned_mark().into_any_element(),
            (false, _) => AvatarStack::new(&self.assignees, px(self.side))
                .limit(MAX_AVATARS)
                .ring_color(ring)
                .into_any_element(),
        }
    }
}

/// The menu marks its trigger selected while it is open.
impl Selectable for AssigneeTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl RenderOnce for AssigneeTrigger {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let lit_target = if pointer.hovered(cx) || self.open {
            1.
        } else {
            0.
        };
        let lit = ease_control((self.id.clone(), "lit"), lit_target, window, cx);
        let inset_target = if pointer.pressed(cx) { PRESS_INSET } else { 0. };
        let inset = ease_control((self.id.clone(), "press"), inset_target, window, cx);
        let hover: Hsla = rgb(colors().hover).into();
        // The rings blend into the pill as it fills in, so that no halo shows around the avatars.
        let ring = self.ring.blend(hover.opacity(lit));
        let marks = self.marks(ring);
        let radius = Pixels::from(self.side / 2. + PADDING);
        let selector = self.id.to_string();
        pointer
            .attach(div().id(self.id))
            .debug_selector(move || selector)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .p(px(PADDING))
            .m(px(-PADDING))
            .cursor_pointer()
            .child(
                div()
                    .absolute()
                    .top(relative(inset))
                    .bottom(relative(inset))
                    .left(relative(inset))
                    .right(relative(inset))
                    .rounded(radius)
                    .bg(hover.opacity(lit)),
            )
            .child(marks)
    }
}
