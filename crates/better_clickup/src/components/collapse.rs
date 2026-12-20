//! An element that folds its place away: as high as its content at first, then a fraction of
//! that height, down to nothing. Its content keeps its own height and is clipped to the place
//! left; a content that grows or shrinks moves the place with it on the next frame. With [`fold_away`], what leaves a list closes
//! its place smoothly instead of the elements after it jumping into place. A gap that should
//! fold away with the element goes inside it, as its padding.

use std::panic::Location;

use gpui_kit::{
    AnimationElement, AnimationExt as _, AnyElement, App, Bounds, ContentMask, Element, ElementId,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Overflow, Pixels, Style, Styled,
    Window, point, relative,
};

use crate::theme::motion::{fade_out, leaving};

pub struct Collapse {
    id: ElementId,
    child: AnyElement,
    /// How far the place is folded away, from 0 (whole) to 1 (gone).
    folded: f32,
}

impl Collapse {
    /// `child` in a place of its own height. `id` names the element across frames, unique
    /// among its siblings: it remembers that height.
    pub fn new(id: impl Into<ElementId>, child: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            child: child.into_any_element(),
            folded: 0.,
        }
    }

    /// Folds the place away by `folded`, from 0 (whole) to 1 (gone).
    pub fn folded(mut self, folded: f32) -> Self {
        self.folded = folded;
        self
    }
}

impl Element for Collapse {
    /// The layout of the content, whose own height the next frames fold.
    type RequestLayoutState = LayoutId;
    type PrepaintState = ();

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
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.flex_shrink = 0.;
        style.overflow = point(Overflow::Hidden, Overflow::Hidden);
        // Until its content's height is known, the place is as high as its content.
        if let Some(height) = whole_height(id, window) {
            style.size.height = (height * (1. - self.folded)).into();
        }
        let child = self.child.request_layout(window, cx);
        (window.request_layout(style, [child], cx), child)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let content_height = window.layout_bounds(*child).size.height;
        remember_whole_height(id, content_height, window);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.child.paint(window, cx);
        });
    }
}

/// The height of the content of the element `id`, once a frame has laid it out whole.
fn whole_height(id: Option<&GlobalElementId>, window: &mut Window) -> Option<Pixels> {
    let id = id?;
    window.with_element_state(id, |height: Option<Option<Pixels>>, _| {
        let height = height.flatten();
        (height, height)
    })
}

/// Remembers `height` as the height of the content of the element `id`, which the next frame
/// folds: the first frame lays the element out whole.
fn remember_whole_height(id: Option<&GlobalElementId>, height: Pixels, window: &mut Window) {
    if let Some(id) = id {
        window.with_element_state(id, |_: Option<Option<Pixels>>, _| ((), Some(height)));
    }
}

/// Fades `element` out while its place folds away, as something
/// that leaves a list of the Spatial design. `id` names it across frames.
pub fn fold_away<E>(element: E, id: impl Into<ElementId>) -> AnimationElement<Collapse>
where
    E: IntoElement + Styled + 'static,
{
    // Each element nests in the one before, so they can share the id.
    let id = id.into();
    let faded = fade_out(element, id.clone());
    Collapse::new(id.clone(), faded)
        .with_animation(id, leaving(), |collapse, folded| collapse.folded(folded))
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::v_flex;
    use gpui_kit::{
        Context, Entity, InteractiveElement as _, ParentElement as _, Render, TestAppContext,
        VisualTestContext, div, px,
    };

    use super::*;

    const BLOCK_HEIGHT: f32 = 40.;
    const GAP: f32 = 8.;

    /// A block of 10 pixels, a folding block of 40 pixels, and a marker after them, in a column
    /// with a gap between its children.
    struct Folding {
        folded: f32,
        block_height: f32,
    }

    impl Render for Folding {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let block =
                Collapse::new("folding", div().h(px(self.block_height))).folded(self.folded);
            v_flex()
                .gap(px(GAP))
                .child(div().h(px(10.)))
                .child(block)
                .child(div().h(px(1.)).debug_selector(|| "after".into()))
        }
    }

    /// Where the marker after the folding block lies once the block is folded by `folded`,
    /// the first frame having laid it out whole.
    fn marker_top_once_folded(folded: f32) -> Pixels {
        let mut cx = TestAppContext::single();
        let (view, cx) = cx.add_window_view(|_, _| Folding {
            folded: 0.,
            block_height: BLOCK_HEIGHT,
        });
        fold(&view, folded, cx);
        marker_top(cx)
    }

    fn marker_top(cx: &mut VisualTestContext) -> Pixels {
        cx.debug_bounds("after")
            .expect("the marker is drawn")
            .origin
            .y
    }

    fn fold(view: &Entity<Folding>, folded: f32, cx: &mut VisualTestContext) {
        view.update(cx, |view, cx| {
            view.folded = folded;
            cx.notify();
        });
        cx.run_until_parked();
    }

    #[test]
    fn keeps_the_height_of_its_content_unfolded() {
        assert_eq!(
            marker_top_once_folded(0.),
            px(10. + GAP + BLOCK_HEIGHT + GAP)
        );
    }

    #[test]
    fn follows_its_content_as_it_grows() {
        let mut cx = TestAppContext::single();
        let (view, cx) = cx.add_window_view(|_, _| Folding {
            folded: 0.5,
            block_height: BLOCK_HEIGHT,
        });
        view.update(cx, |view, cx| {
            view.block_height = 2. * BLOCK_HEIGHT;
            cx.notify();
        });
        cx.run_until_parked();
        // The frame after the content grew lays the place out from its new height.
        fold(&view, 0.5, cx);
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();

        assert_eq!(marker_top(cx), px(10. + GAP + BLOCK_HEIGHT + GAP));
    }

    #[test]
    fn folds_its_place_by_the_fraction_given() {
        assert_eq!(
            marker_top_once_folded(0.5),
            px(10. + GAP + BLOCK_HEIGHT / 2. + GAP)
        );
    }
}
