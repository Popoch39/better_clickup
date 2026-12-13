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
pub(super) const WINDOW_MARGIN: f32 = 24.;
/// The tallest the sheet grows, in a window tall enough.
const MAX_HEIGHT: f32 = 832.;
/// The shortest the sheet is, so that a Task with little to show still opens a sheet, and the
/// skeleton of its Comments fits in it without making it grow.
const MIN_HEIGHT: f32 = 520.;
/// What the tallest sheet keeps besides its Comments: the top bar, the name and the properties of
/// the Task, the title of the activity and the composer.
const AROUND_COMMENTS: f32 = 470.;
/// The shortest the Comments get before they scroll, however little the window leaves.
const MIN_COMMENTS_HEIGHT: f32 = 180.;

/// How far below the top of `window` the sheet stands.
pub(super) fn top(window: &Window) -> Pixels {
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

/// The tallest the Comments are in `window` before they scroll on their own, so that the composer
/// stays in sight under them.
pub(super) fn comments_max_height(window: &Window) -> Pixels {
    let left = max_height(window) - px(AROUND_COMMENTS);
    if left < px(MIN_COMMENTS_HEIGHT) {
        px(MIN_COMMENTS_HEIGHT)
    } else {
        left
    }
}

/// The height of what the sheet shows under its top bar, measured as it is laid out, which the
/// sheet eases its own height towards.
pub(super) struct ContentHeight {
    measured: Rc<Cell<Option<Pixels>>>,
    /// The view of the sheet, drawn again once the height changed.
    sheet: EntityId,
}

impl ContentHeight {
    pub(super) fn new(sheet: EntityId) -> Self {
        Self {
            measured: Rc::default(),
            sheet,
        }
    }

    /// The height last measured, once what the sheet shows has been laid out.
    pub(super) fn get(&self) -> Option<Pixels> {
        self.measured.get()
    }

    /// Forgets the height, as the sheet closes: the next one opens at its own height at once.
    pub(super) fn forget(&self) {
        self.measured.set(None);
    }

    /// An element of no paint, laid over what the sheet shows, which notes its height and draws
    /// the sheet again when it changed.
    pub(super) fn probe(&self) -> impl IntoElement {
        let (measured, sheet) = (Rc::clone(&self.measured), self.sheet);
        canvas(
            move |bounds, _, cx| {
                let height = bounds.size.height;
                if measured.replace(Some(height)) != Some(height) {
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
