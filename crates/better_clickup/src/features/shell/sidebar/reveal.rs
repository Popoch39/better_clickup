//! Scrolls the sidebar to a row the Session reveals. The row is marked as the tree is built, the
//! mark tells where the row is drawn, and the scroll glides there from the next frame on, while
//! what holds the row folds open.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::transition;
use gpui_kit::{
    AnyElement, App, Bounds, ElementId, IntoElement as _, Pixels, ScrollHandle, Styled as _,
    Window, canvas, point, px,
};

use crate::session::SidebarRow;
use crate::theme::motion::{self, SLOW};

/// The space kept between the top of the sidebar and the row it scrolled to: the padding the
/// sidebar has above its first row.
const TOP_MARGIN: f32 = 12.;

/// The scroll of the sidebar, and its glide to the row being revealed.
pub struct SidebarScroll {
    handle: ScrollHandle,
    glide: Option<Glide>,
    /// How many rows were revealed so far, which keys the glide to each.
    revealed: usize,
}

/// The scroll on its way to a row.
struct Glide {
    target: Rc<Target>,
    key: ElementId,
    /// Where the scroll was when the row was first measured.
    from: Option<Pixels>,
    /// Whether the tree was drawn since the row was revealed: a row that is still not
    /// measured then is not in the tree.
    drawn: bool,
}

/// The row being revealed.
struct Target {
    row: SidebarRow,
    /// How far under the top of the scrolled content the row is, once it was drawn.
    top: Cell<Option<Pixels>>,
}

/// Marks the row being revealed as the tree is built, so that it is measured where it is drawn.
#[derive(Clone)]
pub(super) struct RevealMark {
    handle: ScrollHandle,
    target: Option<Rc<Target>>,
}

impl SidebarScroll {
    pub fn new() -> Self {
        Self {
            handle: ScrollHandle::new(),
            glide: None,
            revealed: 0,
        }
    }

    /// Scrolls to `row` over the next frames, in place of the row it was scrolling to.
    pub fn reveal(&mut self, row: SidebarRow) {
        self.revealed += 1;
        self.glide = Some(Glide {
            target: Rc::new(Target {
                row,
                top: Cell::new(None),
            }),
            key: ("sidebar-reveal", self.revealed).into(),
            from: None,
            drawn: false,
        });
    }

    /// Moves the scroll to where it stands on this frame of the glide. Called as the view of
    /// the sidebar renders, before the sidebar is built: the glide draws that view again until
    /// it ends, and nothing runs once it has.
    pub fn advance(&mut self, window: &mut Window, cx: &mut App) {
        let Some(glide) = &mut self.glide else {
            return;
        };
        let top = glide.target.top.get();
        // The glide starts on the frame after the one that measured the row.
        let end = if top.is_some() { 1. } else { 0. };
        let progress = transition(glide.key.clone(), end, motion::eased(SLOW), window, cx);
        let Some(top) = top else {
            if std::mem::replace(&mut glide.drawn, true) {
                self.glide = None;
            }
            return;
        };
        let offset = self.handle.offset();
        let from = *glide.from.get_or_insert(offset.y);
        // gpui holds the offset within what the content allows as it draws: a row near the
        // end of the tree gets as high as the content folding open under it lets it.
        let to = px(TOP_MARGIN) - top;
        self.handle
            .set_offset(point(offset.x, from + (to - from) * progress));
        if progress >= 1. {
            self.glide = None;
        }
    }

    /// What the sidebar needs to follow the scroll and to mark the row being revealed.
    pub(super) fn mark(&self) -> RevealMark {
        RevealMark {
            handle: self.handle.clone(),
            target: self.glide.as_ref().map(|glide| glide.target.clone()),
        }
    }
}

impl RevealMark {
    /// The handle the scrolling area of the sidebar tracks.
    pub fn scroll_handle(&self) -> &ScrollHandle {
        &self.handle
    }

    /// The mark of the row of the Space `space_id`, when it is the row being revealed. It goes
    /// first in what holds the row, where it measures the top of the row and draws nothing.
    pub fn space(&self, space_id: &str) -> Option<AnyElement> {
        self.marker(|row| matches!(row, SidebarRow::Space { space_id: id } if id == space_id))
    }

    /// The mark of the row of the Folder `folder_id`, when it is the row being revealed.
    pub fn folder(&self, folder_id: &str) -> Option<AnyElement> {
        self.marker(
            |row| matches!(row, SidebarRow::Folder { folder_id: id, .. } if id == folder_id),
        )
    }

    fn marker(&self, is_target: impl FnOnce(&SidebarRow) -> bool) -> Option<AnyElement> {
        let target = self
            .target
            .as_ref()
            .filter(|target| is_target(&target.row))?;
        let (handle, target) = (self.handle.clone(), target.clone());
        let measure = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            // gpui draws the row and the scrolling area where the layout puts them, moved by
            // an offset it snaps to the pixel grid. The scroll is part of the offset of the
            // row alone: with each offset taken back, what is left is where the row lies in
            // the scrolled content, to the pixel, wherever the scroll is on its way.
            let offset = window.element_offset().y;
            let row = bounds.top() - window.pixel_snap(offset);
            let area = handle.bounds().top() - window.pixel_snap(offset - handle.offset().y);
            if target.top.replace(Some(row - area)).is_none() {
                // The glide starts on the next frame.
                window.request_animation_frame();
            }
        };
        let marker = canvas(measure, |_, (), _, _| {})
            .absolute()
            .top_0()
            .left_0()
            .size_0();
        Some(marker.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui_kit::{
        Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
        StatefulInteractiveElement as _, TestAppContext, VisualTestContext, div,
    };

    use super::*;

    const ROW_HEIGHT: f32 = 40.;
    /// The height of the scrolling area: two rows and a half.
    const AREA_HEIGHT: f32 = 100.;
    /// Longer than the glide takes.
    const LONG_ENOUGH: Duration = Duration::from_millis(400);

    /// A scrolling area of Space rows, each held as the sidebar holds its rows: the mark first.
    /// The Spaces are named after their place, from 0.
    struct Tree {
        scroll: SidebarScroll,
        spaces: usize,
    }

    impl Render for Tree {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.scroll.advance(window, cx);
            let mark = self.scroll.mark();
            let rows = (0..self.spaces).map(|space| {
                div()
                    .children(mark.space(&space.to_string()))
                    .child(div().h(px(ROW_HEIGHT)))
            });
            div()
                .id("tree")
                .w(px(200.))
                .h(px(AREA_HEIGHT))
                .overflow_y_scroll()
                .track_scroll(mark.scroll_handle())
                .children(rows)
        }
    }

    fn tree_of(spaces: usize, cx: &mut TestAppContext) -> (Entity<Tree>, &mut VisualTestContext) {
        cx.add_window_view(|_, _| Tree {
            scroll: SidebarScroll::new(),
            spaces,
        })
    }

    fn reveal_space(tree: &Entity<Tree>, space: usize, cx: &mut VisualTestContext) {
        tree.update(cx, |tree, cx| {
            let space_id = space.to_string();
            tree.scroll.reveal(SidebarRow::Space { space_id });
            cx.notify();
        });
        cx.run_until_parked();
    }

    /// Draws the tree again after `elapsed`, and answers how far down it is scrolled.
    fn scrolled_after(
        elapsed: Duration,
        tree: &Entity<Tree>,
        cx: &mut VisualTestContext,
    ) -> Pixels {
        cx.executor().advance_clock(elapsed);
        tree.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        -tree.read_with(cx, |tree, _| tree.scroll.handle.offset().y)
    }

    #[test]
    fn glides_to_the_row_revealed_and_stops_with_it_under_the_top_margin() {
        let mut cx = TestAppContext::single();
        let (tree, cx) = tree_of(20, &mut cx);
        let at_the_row = px(10. * ROW_HEIGHT - TOP_MARGIN);

        reveal_space(&tree, 10, cx);

        // The frame after the one that measured the row starts from where the scroll was.
        assert_eq!(scrolled_after(Duration::ZERO, &tree, cx), px(0.));
        let on_the_way = scrolled_after(Duration::from_millis(40), &tree, cx);
        assert!(
            px(0.) < on_the_way && on_the_way < at_the_row,
            "{on_the_way}"
        );
        assert_eq!(scrolled_after(LONG_ENOUGH, &tree, cx), at_the_row);
    }

    #[test]
    fn leaves_the_scroll_alone_once_the_row_is_reached() {
        let mut cx = TestAppContext::single();
        let (tree, cx) = tree_of(20, &mut cx);
        reveal_space(&tree, 10, cx);
        scrolled_after(Duration::ZERO, &tree, cx);
        scrolled_after(LONG_ENOUGH, &tree, cx);

        // The user scrolls away.
        tree.read_with(cx, |tree, _| {
            tree.scroll.handle.set_offset(point(px(0.), px(-80.)));
        });

        assert_eq!(scrolled_after(LONG_ENOUGH, &tree, cx), px(80.));
    }

    #[test]
    fn a_row_near_the_end_goes_as_high_as_the_content_allows() {
        let mut cx = TestAppContext::single();
        let (tree, cx) = tree_of(20, &mut cx);
        let at_the_end = px(20. * ROW_HEIGHT - AREA_HEIGHT);

        reveal_space(&tree, 19, cx);
        scrolled_after(Duration::ZERO, &tree, cx);

        assert_eq!(scrolled_after(LONG_ENOUGH, &tree, cx), at_the_end);
    }

    #[test]
    fn scrolls_back_up_to_a_row_above() {
        let mut cx = TestAppContext::single();
        let (tree, cx) = tree_of(20, &mut cx);
        reveal_space(&tree, 15, cx);
        scrolled_after(Duration::ZERO, &tree, cx);
        scrolled_after(LONG_ENOUGH, &tree, cx);

        reveal_space(&tree, 3, cx);
        scrolled_after(Duration::ZERO, &tree, cx);

        assert_eq!(
            scrolled_after(LONG_ENOUGH, &tree, cx),
            px(3. * ROW_HEIGHT - TOP_MARGIN)
        );
    }

    #[test]
    fn forgets_a_row_that_is_not_in_the_tree() {
        let mut cx = TestAppContext::single();
        let (tree, cx) = tree_of(20, &mut cx);
        reveal_space(&tree, 30, cx);
        scrolled_after(Duration::ZERO, &tree, cx);

        // The row comes into the tree later: the scroll does not jump to it then.
        tree.update(cx, |tree, _| tree.spaces = 40);

        scrolled_after(Duration::ZERO, &tree, cx);
        assert_eq!(scrolled_after(LONG_ENOUGH, &tree, cx), px(0.));
    }
}
