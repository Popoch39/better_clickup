//! The dock floating at the bottom centre of the view of the open List: the view switcher, with
//! the current view under its white pill, which slides to the view chosen. The Calendar view is
//! not built yet, so its entry is shown but disabled. After them, the call to create a Task, which
//! the N key makes too. It slides aside while the drawer of a Task is open, and sinks away while
//! the bulk bar takes its place.

use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, StatefulInteractiveElement as _, Styled as _, Window, div, px,
    rgb,
};

use super::new_task_sheet::NewTaskSheet;
use crate::app::ViewIcon;
use crate::components::{HoverSurface, KeyCap, PointerState};
use crate::preferences::{ListLayout, Preferences};
use crate::theme::metrics::{SHELL_GAP, dock_shadow};
use crate::theme::motion::{SLIDE, ease_control, eased};
use crate::theme::palette::colors;

/// How far above the bottom of the main area the dock floats. The view ends at the padding of
/// the main area, so the dock sits that much less above it.
const BOTTOM: f32 = 22. - SHELL_GAP;
/// The padding of the toolbar around its entries.
const PADDING: f32 = 6.;
const ENTRY_WIDTH: f32 = 104.;
const ENTRY_HEIGHT: f32 = 40.;
const ICON_SIZE: f32 = 16.;
/// The rule between the views and the call to create a Task.
const RULE_HEIGHT: f32 = 24.;
const RULE_MARGIN: f32 = 8.;
const RULE_OPACITY: f32 = 0.16;
/// The call to create a Task: a round accent button, its key cap tinted with its text.
const NEW_TASK_RADIUS: f32 = ENTRY_HEIGHT / 2.;
const NEW_TASK_PADDING_LEFT: f32 = 12.;
const NEW_TASK_PADDING_RIGHT: f32 = 10.;
const NEW_TASK_PRESS_INSET: f32 = 0.025;
const KEY_TINT_OPACITY: f32 = 0.14;
/// How far the dock sinks as it gives way to the bulk bar.
const SINK: f32 = 10.;
/// How high the dock reaches above the bottom of the view, for what floats above it.
pub const DOCK_REACH: f32 = BOTTOM + ENTRY_HEIGHT + 2. * PADDING;
/// The space kept under what scrolls behind the dock, so that its end can scroll clear of it.
pub const DOCK_CLEARANCE: f32 = 92.;

/// The entries of the dock, in its order.
#[derive(Clone, Copy, PartialEq)]
enum Entry {
    List,
    Board,
    Calendar,
}

impl Entry {
    const ALL: [Self; 3] = [Self::List, Self::Board, Self::Calendar];

    fn label(self) -> &'static str {
        match self {
            Self::List => "List",
            Self::Board => "Board",
            Self::Calendar => "Calendar",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::List => "dock-list",
            Self::Board => "dock-board",
            Self::Calendar => "dock-calendar",
        }
    }

    fn icon(self) -> ViewIcon {
        match self {
            Self::List => ViewIcon::List,
            Self::Board => ViewIcon::Board,
            Self::Calendar => ViewIcon::Calendar,
        }
    }

    /// The layout the entry switches to; none for a view not built yet.
    fn layout(self) -> Option<ListLayout> {
        match self {
            Self::List => Some(ListLayout::List),
            Self::Board => Some(ListLayout::Board),
            Self::Calendar => None,
        }
    }

    fn of(layout: ListLayout) -> Self {
        match layout {
            ListLayout::List => Self::List,
            ListLayout::Board => Self::Board,
        }
    }

    /// Where the entry starts along the toolbar, past its padding.
    fn left(self) -> f32 {
        let index = Self::ALL
            .iter()
            .position(|entry| *entry == self)
            .unwrap_or(0);
        PADDING + ENTRY_WIDTH * index as f32
    }
}

#[derive(IntoElement)]
pub struct Dock {
    /// How far the dock is slid sideways from the centre, in logical pixels; left when negative.
    shift: f32,
    /// How far the dock has given way to the bulk bar, from 0 to 1.
    hidden: f32,
    current: ListLayout,
    preferences: Entity<Preferences>,
    new_task: Entity<NewTaskSheet>,
}

impl Dock {
    /// The dock showing `current` as the current view, which keeps the view chosen in
    /// `preferences`, and opens `new_task` at the first Status.
    pub fn new(
        shift: f32,
        current: ListLayout,
        preferences: &Entity<Preferences>,
        new_task: &Entity<NewTaskSheet>,
    ) -> Self {
        Self {
            shift,
            hidden: 0.,
            current,
            preferences: preferences.clone(),
            new_task: new_task.clone(),
        }
    }
}

impl Dock {
    /// Sinks the dock away by `hidden`, from 0 to 1, as the bulk bar takes its place.
    pub fn hidden(mut self, hidden: f32) -> Self {
        self.hidden = hidden;
        self
    }
}

impl RenderOnce for Dock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let current = Entry::of(self.current);
        // The pill slides under the current entry; the entries draw over it.
        let pill_left = transition("dock-pill", current.left(), eased(SLIDE), window, cx);
        let pill = div()
            .absolute()
            .top(px(PADDING))
            .left(px(pill_left))
            .w(px(ENTRY_WIDTH))
            .h(px(ENTRY_HEIGHT))
            .rounded_full()
            .bg(rgb(colors().dock_pill));
        let entries = Entry::ALL.map(|entry| DockEntry {
            entry,
            current: entry == current,
            preferences: self.preferences.clone(),
        });
        let toolbar = h_flex()
            .id("dock")
            .relative()
            .items_center()
            .p(px(PADDING))
            .rounded_full()
            .bg(rgb(colors().ink_panel))
            .shadow(dock_shadow())
            // The view under the dock takes no pointer through it.
            .occlude()
            .child(pill)
            .children(entries)
            .child(rule())
            .child(new_task_button(self.new_task));
        // Spans the main area to centre the toolbar; only the toolbar takes the pointer.
        h_flex()
            .absolute()
            .left(px(self.shift))
            .right(px(-self.shift))
            .bottom(px(BOTTOM - SINK * self.hidden))
            .justify_center()
            .opacity(1. - self.hidden)
            .child(toolbar)
    }
}

/// The thin rule between the views and the call to create a Task.
fn rule() -> impl IntoElement {
    let color: Hsla = rgb(colors().on_ink_panel).into();
    div()
        .flex_none()
        .w(px(1.))
        .h(px(RULE_HEIGHT))
        .mx(px(RULE_MARGIN))
        .bg(color.opacity(RULE_OPACITY))
}

/// "New task" and its key, which opens the field for a new Task at the first Status.
fn new_task_button(new_task: Entity<NewTaskSheet>) -> impl IntoElement {
    let on_accent: Hsla = rgb(colors().on_accent).into();
    let key = KeyCap::new("N")
        .bg(on_accent.opacity(KEY_TINT_OPACITY))
        .text_color(on_accent)
        .font_weight(FontWeight::SEMIBOLD);
    HoverSurface::new("dock-new-task", px(NEW_TASK_RADIUS))
        .resting(rgb(colors().accent))
        .hover_fill(rgb(colors().accent_hover))
        .foreground(on_accent)
        .press_inset(NEW_TASK_PRESS_INSET)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .h(px(ENTRY_HEIGHT))
        .pl(px(NEW_TASK_PADDING_LEFT))
        .pr(px(NEW_TASK_PADDING_RIGHT))
        .font_weight(FontWeight::SEMIBOLD)
        .on_click(move |_, window, cx| {
            new_task.update(cx, |sheet, cx| sheet.open(None, window, cx))
        })
        .child(Icon::new(IconName::Plus).size(px(ICON_SIZE)))
        .child("New task")
        .child(key)
}

/// The entry of one view: ink under the pill when current, light on the dock when it can be
/// chosen, brightening under the pointer, and dimmed when it cannot.
#[derive(IntoElement)]
struct DockEntry {
    entry: Entry,
    current: bool,
    preferences: Entity<Preferences>,
}

impl DockEntry {
    fn color_target(&self, hovered: bool) -> Hsla {
        let color = |hex: u32| -> Hsla { rgb(hex).into() };
        match (self.current, self.entry.layout(), hovered) {
            (true, _, _) => color(colors().on_dock_pill),
            (false, None, _) => color(colors().dock_inactive),
            (false, Some(_), true) => color(colors().on_ink_panel),
            (false, Some(_), false) => color(colors().on_ink_muted),
        }
    }
}

impl RenderOnce for DockEntry {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::from(self.entry.id());
        let pointer = PointerState::track(&id, window, cx);
        let target = self.color_target(pointer.hovered(cx));
        let color = ease_control((id.clone(), "text"), target, window, cx);
        let choice = self.entry.layout().filter(|_| !self.current);
        pointer
            .attach(div().id(id))
            .relative()
            .flex()
            .w(px(ENTRY_WIDTH))
            .h(px(ENTRY_HEIGHT))
            .items_center()
            .justify_center()
            .gap(px(7.))
            .rounded_full()
            .font_weight(FontWeight::MEDIUM)
            .text_color(color)
            .map(|entry| match (self.current, self.entry.layout()) {
                (true, _) => entry.cursor_default(),
                (false, Some(_)) => entry.cursor_pointer(),
                (false, None) => entry.cursor_not_allowed(),
            })
            .when_some(choice, |entry, layout| {
                let preferences = self.preferences;
                entry.on_click(move |_, _, cx| {
                    preferences.update(cx, |preferences, cx| {
                        preferences.set_list_layout(layout, cx);
                    });
                })
            })
            .child(Icon::new(self.entry.icon()).size(px(ICON_SIZE)))
            .child(self.entry.label())
    }
}
