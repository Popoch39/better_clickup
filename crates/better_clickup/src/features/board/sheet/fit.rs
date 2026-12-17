//! How the sheet fits what it shows: its top stays a little under the top of the window, and it is
//! as tall as what it shows, between a floor and what the window leaves it, so that a short Task
//! opens a short sheet. As what it shows grows or shrinks, as its Comments load or as it steps to
//! another Task, only its bottom edge moves, and it glides there.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{EntityId, IntoElement, Pixels, Styled as _, Window, canvas, px};

/// The share of the height of the window left above the sheet.
const TOP_SHARE: f32 = 0.08;
/// The space kept between the sheet and the edges of the window.
pub(in crate::features::board) const WINDOW_MARGIN: f32 = 24.;
/// The tallest the sheet grows, in a window tall enough.
const MAX_HEIGHT: f32 = 832.;
/// The shortest the sheet is, so that a Task with little to show still opens a sheet, and the
/// skeleton of its Comments fits in it without making it grow.
const MIN_HEIGHT: f32 = 520.;

/// How far below the top of `window` the sheet stands.
pub(in crate::features::board) fn top(window: &Window) -> Pixels {
    let share = window.viewport_size().height * TOP_SHARE;
    if share < px(WINDOW_MARGIN) {
        px(WINDOW_MARGIN)
    } else {
        share
    }
}

/// The tallest the sheet can be in `window`: what the window leaves it under its top, up to its
/// own limit.
pub(super) fn max_height(window: &Window) -> Pixels {
    let available = window.viewport_size().height - top(window) - px(WINDOW_MARGIN);
    if available < px(MAX_HEIGHT) {
        available
    } else {
        px(MAX_HEIGHT)
    }
}

/// The shortest the sheet is in `window`, unless the window leaves it less.
pub(super) fn min_height(window: &Window) -> Pixels {
    let max = max_height(window);
    if max < px(MIN_HEIGHT) {
        max
    } else {
        px(MIN_HEIGHT)
    }
}

/// One of the heights the sheet measures as it is laid out.
#[derive(Clone, Copy)]
pub(super) enum Part {
    /// What the left pane shows: the cover, name, properties, description and Subtasks.
    Details,
    /// The right pane, as tall as the body of the sheet.
    Activity,
    /// The room the Comments scroll in, within the right pane.
    CommentsRoom,
    /// The Comments themselves, as tall as they would be without scrolling.
    Comments,
}

/// The heights of what the two panes of the sheet show, measured as they are laid out, which the
/// sheet eases its own height towards: that of the taller pane, as it would be without scrolling.
pub(super) struct ContentHeight {
    measured: Rc<[Cell<Option<Pixels>>; 4]>,
    /// The view of the sheet, drawn again once a height changed.
    sheet: EntityId,
}

impl ContentHeight {
    pub(super) fn new(sheet: EntityId) -> Self {
        Self {
            measured: Rc::default(),
            sheet,
        }
    }

    /// The height of the taller pane, once both have been laid out. The right pane would be as
    /// tall as it is, less the room of its Comments, plus the Comments themselves.
    pub(super) fn get(&self) -> Option<Pixels> {
        let [details, activity, room, comments] = self.measured.as_ref();
        let details = details.get()?;
        let activity = activity.get()? - room.get()? + comments.get()?;
        Some(if details > activity {
            details
        } else {
            activity
        })
    }

    /// Forgets the heights, as the sheet closes: the next one opens at its own height at once.
    pub(super) fn forget(&self) {
        for height in self.measured.iter() {
            height.set(None);
        }
    }

    /// An element of no paint, laid over `part`, which notes its height and draws the sheet
    /// again when it changed.
    pub(super) fn probe(&self, part: Part) -> impl IntoElement {
        let (measured, sheet) = (Rc::clone(&self.measured), self.sheet);
        canvas(
            move |bounds, _, cx| {
                let height = bounds.size.height;
                if measured[part as usize].replace(Some(height)) != Some(height) {
                    // Deferred: the sheet is not notified while it draws.
                    cx.defer(move |cx| cx.notify(sheet));
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}
