//! What opens the menu of a field a Task has no value for, from its card: the faint icon of the
//! field, as large as the flag of no priority, shown only while the card is under the pointer or
//! its menu is open. It fills in under the pointer as every Spatial control.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Selectable};
use gpui_kit::{
    App, ElementId, IntoElement, ParentElement as _, RenderOnce, StatefulInteractiveElement as _,
    Styled as _, Window, px, rgb,
};

use crate::components::HoverSurface;
use crate::theme::metrics::RADIUS_SMALL;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

/// The icon, and the square it sits in, which the pointer fills: those of the flag of no priority.
const ICON_SIZE: f32 = 15.;
const BOX_SIDE: f32 = 26.;

#[derive(IntoElement)]
pub struct EmptyFieldTrigger {
    id: ElementId,
    icon: Icon,
    label: &'static str,
    /// Whether the card is under the pointer, which shows the icon.
    revealed: bool,
    /// Whether its menu is open.
    open: bool,
}

impl EmptyFieldTrigger {
    /// The trigger showing `icon`, telling `label` under the pointer.
    pub fn new(id: impl Into<ElementId>, icon: impl Into<Icon>, label: &'static str) -> Self {
        Self {
            id: id.into(),
            icon: icon.into(),
            label,
            revealed: false,
            open: false,
        }
    }

    /// Shows the icon while `revealed`.
    pub fn revealed(mut self, revealed: bool) -> Self {
        self.revealed = revealed;
        self
    }
}

/// The menu marks its trigger selected while it is open.
impl Selectable for EmptyFieldTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl RenderOnce for EmptyFieldTrigger {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.revealed || self.open;
        let opacity = ease_control(
            (self.id.clone(), "reveal"),
            f32::from(u8::from(shown)),
            window,
            cx,
        );
        let label = self.label;
        HoverSurface::new(self.id, px(RADIUS_SMALL))
            .selected(self.open)
            .foreground(rgb(colors().muted))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(BOX_SIDE))
            .opacity(opacity)
            .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
            .child(self.icon.size(px(ICON_SIZE)))
    }
}
