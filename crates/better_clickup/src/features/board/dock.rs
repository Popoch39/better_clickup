//! The dock floating at the bottom centre of the Board view: the view switcher, with the Board
//! view current under its white pill. The List and Calendar views are not built yet, so their
//! entries are shown but disabled. It slides aside while the drawer of a Task is open.

use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Styled as _, Window, div, px, rgb,
};

use crate::app::ViewIcon;
use crate::theme::metrics::{SHELL_GAP, dock_shadow};
use crate::theme::palette::{DOCK_INACTIVE, INK, SURFACE};

/// How far above the bottom of the main area the dock floats. The Board view ends at the
/// padding of the main area, so the dock sits that much less above it.
const BOTTOM: f32 = 22. - SHELL_GAP;
/// The padding of the toolbar around its entries.
const PADDING: f32 = 6.;
const ENTRY_WIDTH: f32 = 104.;
const ENTRY_HEIGHT: f32 = 40.;
const ICON_SIZE: f32 = 16.;
/// How high the dock reaches above the bottom of the Board view, for what floats above it.
pub const DOCK_REACH: f32 = BOTTOM + ENTRY_HEIGHT + 2. * PADDING;

/// The views of a List, in the order of the dock.
#[derive(Clone, Copy, PartialEq)]
enum View {
    List,
    Board,
    Calendar,
}

impl View {
    const ALL: [Self; 3] = [Self::List, Self::Board, Self::Calendar];

    fn label(self) -> &'static str {
        match self {
            Self::List => "List",
            Self::Board => "Board",
            Self::Calendar => "Calendar",
        }
    }

    fn icon(self) -> ViewIcon {
        match self {
            Self::List => ViewIcon::List,
            Self::Board => ViewIcon::Board,
            Self::Calendar => ViewIcon::Calendar,
        }
    }
}

/// The view the dock shows as current: the only one built so far.
const CURRENT: View = View::Board;

#[derive(IntoElement)]
pub struct Dock {
    /// How far the dock is slid sideways from the centre, in logical pixels; left when negative.
    shift: f32,
}

impl Dock {
    pub fn new(shift: f32) -> Self {
        Self { shift }
    }
}

impl RenderOnce for Dock {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // The pill sits under the current entry; the entries draw over it.
        let current_index = View::ALL
            .iter()
            .position(|view| *view == CURRENT)
            .unwrap_or(0);
        let pill = div()
            .absolute()
            .top(px(PADDING))
            .left(px(PADDING + ENTRY_WIDTH * current_index as f32))
            .w(px(ENTRY_WIDTH))
            .h(px(ENTRY_HEIGHT))
            .rounded_full()
            .bg(rgb(SURFACE));
        let toolbar = h_flex()
            .id("dock")
            .relative()
            .items_center()
            .p(px(PADDING))
            .rounded_full()
            .bg(rgb(INK))
            .shadow(dock_shadow())
            // The board under the dock takes no pointer through it.
            .occlude()
            .child(pill)
            .children(View::ALL.map(entry));
        // Spans the main area to centre the toolbar; only the toolbar takes the pointer.
        h_flex()
            .absolute()
            .left(px(self.shift))
            .right(px(-self.shift))
            .bottom(px(BOTTOM))
            .justify_center()
            .child(toolbar)
    }
}

/// The entry of one view: white under the pill when current, dimmed and unavailable otherwise.
fn entry(view: View) -> impl IntoElement {
    let current = view == CURRENT;
    let color: Hsla = if current {
        rgb(INK)
    } else {
        rgb(DOCK_INACTIVE)
    }
    .into();
    h_flex()
        .id(view.label())
        .relative()
        .w(px(ENTRY_WIDTH))
        .h(px(ENTRY_HEIGHT))
        .items_center()
        .justify_center()
        .gap(px(7.))
        .rounded_full()
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .map(|entry| {
            if current {
                entry.cursor_default()
            } else {
                entry.cursor_not_allowed()
            }
        })
        .child(Icon::new(view.icon()).size(px(ICON_SIZE)))
        .child(view.label())
}
