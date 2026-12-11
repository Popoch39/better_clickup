//! A block of a scrolling area that builds its content only while it is on screen. A long list
//! made of such blocks scrolls by building the few that show: the others are empty boxes that
//! hold their place.

use std::panic::Location;

use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement as _, LayoutId, ParentElement as _, Pixels, Style, Styled as _,
    Window, div, px, relative, size,
};

/// How far the height of a block may be from the one it held and still count as the same, so
/// that a rounding of the layout does not ask for another frame.
const SAME_HEIGHT: f32 = 0.5;

type Build = Box<dyn FnOnce(&mut Window, &mut App) -> AnyElement>;

/// As wide as what holds it, and as high as its content. Off screen it keeps the height its
/// content last had, so the scrolling area keeps its extent; content whose height changed
/// meanwhile is put right on the frame after it comes back. `id` names the block across frames,
/// unique among its siblings.
pub struct LazyBlock {
    id: ElementId,
    build: Option<Build>,
}

/// What a block remembers from its last frame.
#[derive(Clone, Copy, Default)]
struct Seen {
    height: Pixels,
    /// Whether the block was off screen, so that the next frame lays out an empty box for it.
    hidden: bool,
}

impl LazyBlock {
    pub fn new(
        id: impl Into<ElementId>,
        build: impl FnOnce(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            build: Some(Box::new(build)),
        }
    }
}

impl Element for LazyBlock {
    /// The content, when it was laid out in the place of the block.
    type RequestLayoutState = Option<AnyElement>;
    /// The content, when it is on screen.
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let seen = last_seen(id, window);
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.flex_shrink = 0.;
        if seen.hidden && seen.height > Pixels::ZERO {
            style.size.height = seen.height.into();
            return (window.request_layout(style, None, cx), None);
        }
        let mut content = self.build.take().map(|build| build(window, cx));
        let child = content
            .as_mut()
            .map(|content| content.request_layout(window, cx));
        (window.request_layout(style, child, cx), content)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        laid_out: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let on_screen = window.content_mask().bounds.intersects(&bounds);
        let mut height = bounds.size.height;
        let content = match (laid_out.take(), on_screen) {
            (_, false) => None,
            (Some(mut content), true) => {
                content.prepaint(window, cx);
                Some(content)
            }
            (None, true) => self.build.take().map(|build| {
                let (content, measured) = bring_in(build, bounds, window, cx);
                if (measured - height).abs() > px(SAME_HEIGHT) {
                    // The next frame lays the content out in place, at the height it has now.
                    window.request_animation_frame();
                }
                height = measured;
                content
            }),
        };
        let seen = Seen {
            height,
            hidden: !on_screen,
        };
        remember(id, seen, window);
        content
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        content: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(content) = content {
            content.paint(window, cx);
        }
    }
}

/// Builds the content of a block that has just come on screen where its empty box lies, and
/// answers it with its height.
fn bring_in(
    build: Build,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, Pixels) {
    let width = bounds.size.width;
    // Held to the width of the block, as the block holds it when it lays out in place.
    let mut content = div().w(width).child(build(window, cx)).into_any_element();
    let available = size(AvailableSpace::Definite(width), AvailableSpace::MinContent);
    let measured = content.layout_as_root(available, window, cx);
    content.prepaint_at(bounds.origin, window, cx);
    (content, measured.height)
}

/// What the block `id` remembers from its last frame: nothing on its first one.
fn last_seen(id: Option<&GlobalElementId>, window: &mut Window) -> Seen {
    let Some(id) = id else {
        return Seen::default();
    };
    window.with_element_state(id, |seen: Option<Seen>, _| {
        let seen = seen.unwrap_or_default();
        (seen, seen)
    })
}

fn remember(id: Option<&GlobalElementId>, seen: Seen, window: &mut Window) {
    if let Some(id) = id {
        window.with_element_state(id, |_: Option<Seen>, _| ((), seen));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::{
        Context, Entity, InteractiveElement as _, IntoElement, Render, ScrollDelta, ScrollEvent,
        StatefulInteractiveElement as _, TestAppContext, VisualTestContext, point,
    };

    use super::*;

    const BLOCKS: usize = 20;
    const BLOCK_HEIGHT: f32 = 40.;
    /// The height of the scrolling area: two blocks and a half.
    const AREA_HEIGHT: f32 = 100.;

    /// A scrolling area of blocks, which notes each block that builds its content.
    struct Scroller {
        built: Rc<RefCell<Vec<usize>>>,
    }

    impl Render for Scroller {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let blocks = (0..BLOCKS).map(|index| {
                let built = self.built.clone();
                LazyBlock::new(index, move |_, _| {
                    built.borrow_mut().push(index);
                    div().h(px(BLOCK_HEIGHT)).into_any_element()
                })
            });
            div()
                .id("scroller")
                .w(px(200.))
                .h(px(AREA_HEIGHT))
                .overflow_y_scroll()
                .children(blocks)
        }
    }

    /// Draws the area again, and answers the blocks that built their content for that frame.
    fn built_on_next_frame(
        scroller: &Entity<Scroller>,
        built: &RefCell<Vec<usize>>,
        cx: &mut VisualTestContext,
    ) -> Vec<usize> {
        built.borrow_mut().clear();
        scroller.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        built.borrow().clone()
    }

    fn scroll_down(distance: f32, cx: &mut VisualTestContext) {
        cx.simulate_event(ScrollEvent {
            position: point(px(10.), px(10.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-distance))),
            ..Default::default()
        });
    }

    #[test]
    fn builds_every_block_once_then_only_those_on_screen() {
        let built = Rc::new(RefCell::new(Vec::new()));
        let mut cx = TestAppContext::single();
        let (scroller, cx) = cx.add_window_view(|_, _| Scroller {
            built: built.clone(),
        });

        assert_eq!(*built.borrow(), (0..BLOCKS).collect::<Vec<_>>());
        assert_eq!(built_on_next_frame(&scroller, &built, cx), [0, 1, 2]);
    }

    #[test]
    fn builds_the_blocks_a_scroll_brings_on_screen_on_that_frame() {
        let built = Rc::new(RefCell::new(Vec::new()));
        let mut cx = TestAppContext::single();
        let (scroller, cx) = cx.add_window_view(|_, _| Scroller {
            built: built.clone(),
        });
        built_on_next_frame(&scroller, &built, cx);
        built.borrow_mut().clear();

        // Past ten blocks: the blocks off screen kept their height, or the area would not
        // scroll this far.
        scroll_down(10. * BLOCK_HEIGHT + 10., cx);

        // The blocks that were on screen lay out once more, before they are known to be gone.
        assert_eq!(*built.borrow(), [0, 1, 2, 10, 11, 12]);
        assert_eq!(built_on_next_frame(&scroller, &built, cx), [10, 11, 12]);
    }
}
