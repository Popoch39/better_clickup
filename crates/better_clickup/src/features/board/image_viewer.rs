//! The image of a Task viewed on its own, over the whole window: opened from the cover of its
//! sheet, it shows the image whole, as large as the window allows at its own pixels, over a dark
//! scrim. Escape, a click beside the image or its close button closes it, and gives the focus
//! back to what had it.
//!
//! A view of its own, cached by the shell over the whole window: a frame of the viewer draws it
//! again, and not the sheet nor the board under it.

use std::sync::Arc;

use gpui_kit::base::Presence;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, Global, Hsla,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, RenderImage,
    Size, Stateful, StatefulInteractiveElement as _, StyleRefinement, Styled as _, WeakFocusHandle,
    Window, div, img, px, rgb, size, white,
};

use super::card_cover::{Cover, unavailable};
use crate::components::{CloseButton, Shimmer};
use crate::theme::metrics::{RADIUS_PANEL, sheet_shadow};
use crate::theme::motion::{self, OVERLAY, QUICK, fade_in};
use crate::theme::palette::colors;

gpui_kit::actions!(image_viewer, [Close]);

const KEY_CONTEXT: &str = "ImageViewer";
/// How much the scrim darkens what the window shows: more than under a sheet, so that the image
/// stands out.
const SCRIM_OPACITY: f32 = 0.78;
/// The room kept around the image, from the edges of the window.
const WINDOW_MARGIN: f32 = 56.;
/// The size of the room the image takes while it loads or when it cannot be read.
const PLACEHOLDER: Size<f32> = Size {
    width: 480.,
    height: 300.,
};
/// How small the image starts as it comes in, as a share of its size.
const START_SCALE: f32 = 0.96;
/// How far below its place the image starts as it comes in.
const RISE: f32 = 10.;
const CLOSE_SIDE: f32 = 36.;
const CLOSE_ICON_SIZE: f32 = 18.;
const CLOSE_INSET: f32 = 16.;

/// Binds the keys of the image viewer. Called once, at startup.
pub fn bind_image_viewer_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Close, Some(KEY_CONTEXT))]);
}

/// The image viewer of the application: there is one, which every sheet opens.
struct GlobalImageViewer(Entity<ImageViewer>);

impl Global for GlobalImageViewer {}

pub struct ImageViewer {
    /// The cover whose image shows; kept as the viewer leaves, so that it fades out whole.
    cover: Option<Cover>,
    is_open: bool,
    focus_handle: FocusHandle,
    /// What had the focus before the viewer opened, which gets it back as it closes.
    focus_before: Option<WeakFocusHandle>,
}

impl ImageViewer {
    /// The image viewer of the application, made the first time it is asked for.
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(GlobalImageViewer(viewer)) = cx.try_global::<GlobalImageViewer>() {
            return viewer.clone();
        }
        let viewer = cx.new(Self::new);
        cx.set_global(GlobalImageViewer(viewer.clone()));
        viewer
    }

    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            cover: None,
            is_open: false,
            focus_handle: cx.focus_handle(),
            focus_before: None,
        }
    }

    /// Where the viewer lies: over the whole window. A cached view is laid out from this style,
    /// not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
    }

    /// Shows the image of `cover` whole, and takes the keyboard focus so that Escape closes it.
    pub fn open(&mut self, cover: Cover, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_before = window.focused(cx).map(|focused| focused.downgrade());
        window.focus(&self.focus_handle, cx);
        self.cover = Some(cover);
        self.is_open = true;
        cx.notify();
    }

    /// Closes the viewer: what had the focus gets it back.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_open {
            return;
        }
        self.is_open = false;
        match self.focus_before.take().and_then(|focus| focus.upgrade()) {
            Some(focus) => window.focus(&focus, cx),
            None => window.blur(cx),
        }
        cx.notify();
    }

    fn close(&mut self, _: &Close, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(window, cx);
    }

    /// The ink that dims what the window shows, as far in as `progress`. A click on it closes
    /// the viewer. It takes the pointer only while the viewer is open, not as it leaves.
    fn scrim(&self, progress: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let shadow: Hsla = rgb(colors().shadow).into();
        div()
            .id("image-viewer-scrim")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(shadow.opacity(SCRIM_OPACITY * progress))
            .when(self.is_open, |scrim| {
                scrim
                    .occlude()
                    .on_click(cx.listener(|viewer, _, window, cx| viewer.dismiss(window, cx)))
            })
    }

    /// The button at the top right of the window that closes the viewer.
    fn close_button(&self, progress: f32, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .top(px(CLOSE_INSET))
            .right(px(CLOSE_INSET))
            .opacity(progress)
            .child(
                CloseButton::new("image-viewer-close", px(CLOSE_SIDE), px(CLOSE_ICON_SIZE))
                    .foreground(white())
                    .on_click(cx.listener(|viewer, _, window, cx| viewer.dismiss(window, cx))),
            )
    }
}

impl Render for ImageViewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The image comes in a little slower than it leaves.
        let duration = if self.is_open { OVERLAY } else { QUICK };
        let presence = Presence::new("image-viewer", self.is_open)
            .transition(motion::eased(duration))
            .sample(window, cx);
        let layer = div().size_full();
        let Some(cover) = self.cover.clone().filter(|_| presence.should_render()) else {
            // Closed, the viewer draws nothing and takes no pointer.
            return layer;
        };
        let progress = presence.progress;
        let shown = shown_image(&cover, window, cx);
        layer
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::close))
            .flex()
            .items_center()
            .justify_center()
            .child(self.scrim(progress, cx))
            .child(arriving(shown, progress))
            .child(self.close_button(progress, cx))
    }
}

/// The image of `cover` as far as it is loaded, at the size it shows at: a shimmer while it
/// loads, a word when it cannot be read.
fn shown_image(cover: &Cover, window: &mut Window, cx: &mut App) -> (AnyElement, Size<f32>) {
    match cover.load_whole(window, cx) {
        None => (
            Shimmer::new(PLACEHOLDER.width)
                .size_full()
                .rounded(px(RADIUS_PANEL))
                .into_any_element(),
            PLACEHOLDER,
        ),
        Some(Err(_)) => (
            unavailable()
                .rounded(px(RADIUS_PANEL))
                .bg(rgb(colors().surface))
                .into_any_element(),
            PLACEHOLDER,
        ),
        Some(Ok(image)) => {
            let shown = shown_size(&image, window);
            let picture = img(image).size_full().rounded(px(RADIUS_PANEL));
            let id = format!("image-viewer-{}", cover.image_id());
            (
                fade_in(div().size_full().child(picture), id).into_any_element(),
                shown,
            )
        }
    }
}

/// The size `image` shows at: its own pixels on the screen, shrunk to stand whole within the
/// window and its margins.
fn shown_size(image: &Arc<RenderImage>, window: &Window) -> Size<f32> {
    let pixels = image.size(0);
    let scale = window.scale_factor();
    let natural = size(
        pixels.width.0 as f32 / scale,
        pixels.height.0 as f32 / scale,
    );
    let viewport = window.viewport_size();
    let room = size(
        (f32::from(viewport.width) - 2. * WINDOW_MARGIN).max(1.),
        (f32::from(viewport.height) - 2. * WINDOW_MARGIN).max(1.),
    );
    within(natural, room)
}

/// `natural` shrunk to stand whole within `room`, keeping its shape; never enlarged.
fn within(natural: Size<f32>, room: Size<f32>) -> Size<f32> {
    let shrink = (room.width / natural.width.max(1.))
        .min(room.height / natural.height.max(1.))
        .min(1.);
    size(natural.width * shrink, natural.height * shrink)
}

/// `shown`, at its size, growing to it and rising to its place as `progress` goes from 0 to 1.
/// A click on it is not one on the scrim under it.
fn arriving((shown, shown_size): (AnyElement, Size<f32>), progress: f32) -> Div {
    let scale = START_SCALE + (1. - START_SCALE) * progress;
    div()
        .relative()
        .top(px(RISE * (1. - progress)))
        .w(px(shown_size.width * scale))
        .h(px(shown_size.height * scale))
        .opacity(progress)
        .rounded(px(RADIUS_PANEL))
        .shadow(sheet_shadow(progress))
        .occlude()
        .child(shown)
}

#[cfg(test)]
mod tests {
    use clickup::Attachment;
    use gpui_kit::{TestAppContext, VisualTestContext, point};

    use super::*;

    fn screenshot() -> Cover {
        let attachment = Attachment {
            id: "shot".to_owned(),
            name: "shot.png".to_owned(),
            extension: Some("png".to_owned()),
            url: "https://attachments.example/shot.png".to_owned(),
            thumbnail_url: None,
        };
        Cover::of(&[attachment], true).expect("an image gives a cover")
    }

    /// A window that shows the viewer, open on a screenshot.
    fn open_viewer(cx: &mut TestAppContext) -> (Entity<ImageViewer>, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let (viewer, cx) = cx.add_window_view(|_, cx| ImageViewer::new(cx));
        cx.simulate_resize(size(px(1200.), px(800.)));
        viewer.update_in(cx, |viewer, window, cx| {
            viewer.open(screenshot(), window, cx)
        });
        cx.run_until_parked();
        (viewer, cx)
    }

    #[test]
    fn escape_closes_the_viewer() {
        let mut cx = TestAppContext::single();
        let (viewer, cx) = open_viewer(&mut cx);

        cx.dispatch_action(Close);

        assert!(!viewer.read_with(cx, |viewer, _| viewer.is_open));
    }

    #[test]
    fn a_click_beside_the_image_closes_the_viewer() {
        let mut cx = TestAppContext::single();
        let (viewer, cx) = open_viewer(&mut cx);

        cx.simulate_click(point(px(8.), px(400.)), gpui_kit::Modifiers::none());

        assert!(!viewer.read_with(cx, |viewer, _| viewer.is_open));
    }

    #[test]
    fn an_image_larger_than_the_window_is_shrunk_to_stand_whole() {
        let shown = within(size(3000., 1000.), size(1500., 900.));

        assert_eq!((shown.width, shown.height), (1500., 500.));
    }

    #[test]
    fn an_image_smaller_than_the_window_shows_at_its_own_size() {
        let shown = within(size(379., 714.), size(1500., 900.));

        assert_eq!((shown.width, shown.height), (379., 714.));
    }
}
