//! The viewer itself: a view of its own, cached by the shell over the whole window, so that a frame
//! of the viewer draws it again, and not the sheet nor the board under it. Opened from an image of
//! a Task, it shows that image whole over a dark scrim, with the others of the Task a step away.
//! Escape, a click beside the image or its close button closes it, and gives the focus back to
//! what had it.

use gpui_kit::base::Presence;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Div, ElementId, Entity, FocusHandle, Global,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, ScrollHandle,
    Stateful, StatefulInteractiveElement as _, StyleRefinement, Styled as _, WeakFocusHandle,
    Window, div,
};

use super::controls::{self, Way, scrim_color};
use super::filmstrip::filmstrip;
use super::gallery::{Gallery, task_gallery};
use super::stage::{self, arriving};
use crate::features::board::state::Board;
use crate::theme::motion::{self, OVERLAY, QUICK, SWITCH_SHIFT};

gpui_kit::actions!(image_viewer, [Close, Previous, Next]);

const KEY_CONTEXT: &str = "ImageViewer";
/// How much the scrim darkens what the window shows: more than under a sheet, so that the image
/// and the controls around it stand out.
const SCRIM_OPACITY: f32 = 0.9;

/// Binds the keys of the image viewer. Called once, at startup.
pub fn bind_image_viewer_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Close, Some(KEY_CONTEXT)),
        KeyBinding::new("left", Previous, Some(KEY_CONTEXT)),
        KeyBinding::new("right", Next, Some(KEY_CONTEXT)),
    ]);
}

/// The image viewer of the application: there is one, which every sheet and drawer opens.
struct GlobalImageViewer(Entity<ImageViewer>);

impl Global for GlobalImageViewer {}

pub struct ImageViewer {
    /// The images viewed; kept as the viewer leaves, so that it fades out whole.
    gallery: Option<Gallery>,
    is_open: bool,
    /// Which way the image last changed: -1 back, 1 forward.
    direction: f32,
    /// How many times the image changed since the viewer opened, which keys its slide in: none
    /// slides in as the viewer opens.
    switches: usize,
    /// Scrolls the strip of thumbnails to the one shown.
    filmstrip: ScrollHandle,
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
            gallery: None,
            is_open: false,
            direction: 0.,
            switches: 0,
            filmstrip: ScrollHandle::new(),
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

    /// Views the image `image_id` of the Task `task_id` of `board` whole, with the other images
    /// of the Task a step away.
    pub fn view_task_image(
        board: &Entity<Board>,
        task_id: &str,
        image_id: &str,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(gallery) = task_gallery(board.read(cx), task_id) else {
            return;
        };
        let gallery = gallery.showing(image_id);
        Self::global(cx).update(cx, |viewer, cx| viewer.open(gallery, window, cx));
    }

    /// Shows the image `gallery` shows, and takes the keyboard focus so that the keys go through
    /// the gallery and Escape closes it.
    pub fn open(&mut self, gallery: Gallery, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_open {
            self.focus_before = window.focused(cx).map(|focused| focused.downgrade());
        }
        window.focus(&self.focus_handle, cx);
        self.filmstrip.scroll_to_item(gallery.current_index());
        self.gallery = Some(gallery);
        self.is_open = true;
        self.direction = 0.;
        self.switches = 0;
        cx.notify();
    }

    /// Closes the viewer: what had the focus gets it back.
    pub(super) fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    /// Shows the image at `index` in the gallery, sliding in from the side it lies on.
    pub(super) fn show(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(gallery) = self.gallery.as_mut() else {
            return;
        };
        let from = gallery.current_index();
        if !gallery.select(index) {
            return;
        }
        self.direction = if index > from { 1. } else { -1. };
        self.switches += 1;
        self.filmstrip.scroll_to_item(index);
        cx.notify();
    }

    /// Shows the image before or after the one shown, if there is one.
    pub(super) fn go(&mut self, way: Way, cx: &mut Context<Self>) {
        let Some(current) = self.gallery.as_ref().map(Gallery::current_index) else {
            return;
        };
        let target = match way {
            Way::Previous => current.checked_sub(1),
            Way::Next => Some(current + 1),
        };
        if let Some(index) = target {
            self.show(index, cx);
        }
    }

    fn close(&mut self, _: &Close, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(window, cx);
    }

    fn previous(&mut self, _: &Previous, _: &mut Window, cx: &mut Context<Self>) {
        self.go(Way::Previous, cx);
    }

    fn next(&mut self, _: &Next, _: &mut Window, cx: &mut Context<Self>) {
        self.go(Way::Next, cx);
    }

    /// What keys the slide of the image in, and how far to the side it starts: nothing until the
    /// image changes once the viewer is open.
    fn switch(&self) -> Option<(ElementId, f32)> {
        (self.switches > 0).then(|| {
            (
                ElementId::from(("image-viewer-switch", self.switches)),
                self.direction * SWITCH_SHIFT,
            )
        })
    }

    /// The ink that dims what the window shows, as far in as `progress`. A click on it closes
    /// the viewer. It takes the pointer only while the viewer is open, not as it leaves.
    fn scrim(&self, progress: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("image-viewer-scrim")
            .absolute()
            .inset_0()
            .bg(scrim_color(SCRIM_OPACITY * progress))
            .when(self.is_open, |scrim| {
                scrim
                    .occlude()
                    .on_click(cx.listener(|viewer, _, window, cx| viewer.dismiss(window, cx)))
            })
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
        let Some(gallery) = self.gallery.as_ref().filter(|_| presence.should_render()) else {
            // Closed, the viewer draws nothing and takes no pointer.
            return layer;
        };
        let progress = presence.progress;
        let several = gallery.count() > 1;
        load_neighbours(gallery, window, cx);
        let shown = stage::shown_image(gallery.current(), stage::room(window, several), window, cx);
        let image = arriving(shown, progress, self.switch());
        let content = v_flex()
            .absolute()
            .inset_0()
            .child(controls::top_bar(gallery, progress, cx))
            .child(stage_area(image).when(several, |area| {
                area.child(controls::arrows(gallery, progress, window, cx))
            }))
            .when(several, |content| {
                content.child(filmstrip(gallery, &self.filmstrip, progress, cx))
            });
        layer
            .relative()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::close))
            .on_action(cx.listener(Self::previous))
            .on_action(cx.listener(Self::next))
            .child(self.scrim(progress, cx))
            .child(content)
    }
}

/// The room between the bars, with `image` in its middle.
fn stage_area(image: Div) -> Div {
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .items_center()
        .justify_center()
        .child(image)
}

/// Starts loading the images either side of the one shown, so that the next one shows at once.
fn load_neighbours(gallery: &Gallery, window: &mut Window, cx: &mut App) {
    for image in gallery.neighbours() {
        image.cover().load_whole(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use clickup::Attachment;
    use gpui_kit::{Modifiers, TestAppContext, VisualTestContext, point, px, size};

    use super::*;

    fn screenshot(id: &str) -> Attachment {
        Attachment {
            id: id.to_owned(),
            name: format!("{id}.png"),
            extension: Some("png".to_owned()),
            url: format!("https://attachments.example/{id}.png"),
            thumbnail_url: None,
        }
    }

    /// A window that shows the viewer, open on the first of `shots` screenshots.
    fn open_viewer(
        shots: usize,
        cx: &mut TestAppContext,
    ) -> (Entity<ImageViewer>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_image_viewer_keys(cx);
        });
        let attachments: Vec<Attachment> = (0..shots)
            .map(|shot| screenshot(&format!("shot-{shot}")))
            .collect();
        let gallery =
            Gallery::of_task(&[], &attachments, true, &[]).expect("images give a gallery");
        let (viewer, cx) = cx.add_window_view(|_, cx| ImageViewer::new(cx));
        cx.simulate_resize(size(px(1200.), px(800.)));
        viewer.update_in(cx, |viewer, window, cx| viewer.open(gallery, window, cx));
        cx.run_until_parked();
        (viewer, cx)
    }

    fn shown_index(viewer: &Entity<ImageViewer>, cx: &mut VisualTestContext) -> Option<usize> {
        viewer.read_with(cx, |viewer, _| {
            viewer.gallery.as_ref().map(Gallery::current_index)
        })
    }

    #[test]
    fn escape_closes_the_viewer() {
        let mut cx = TestAppContext::single();
        let (viewer, cx) = open_viewer(1, &mut cx);

        cx.simulate_keystrokes("escape");

        assert!(!viewer.read_with(cx, |viewer, _| viewer.is_open));
    }

    #[test]
    fn a_click_beside_the_image_closes_the_viewer() {
        let mut cx = TestAppContext::single();
        let (viewer, cx) = open_viewer(1, &mut cx);

        cx.simulate_click(point(px(8.), px(400.)), Modifiers::none());

        assert!(!viewer.read_with(cx, |viewer, _| viewer.is_open));
    }

    #[test]
    fn the_right_key_shows_the_next_image() {
        let mut cx = TestAppContext::single();
        let (viewer, cx) = open_viewer(3, &mut cx);

        cx.simulate_keystrokes("right right");

        assert_eq!(shown_index(&viewer, cx), Some(2));
    }

    #[test]
    fn the_right_key_on_the_last_image_stays_on_it() {
        let mut cx = TestAppContext::single();
        let (viewer, cx) = open_viewer(2, &mut cx);

        cx.simulate_keystrokes("right right");

        assert_eq!(shown_index(&viewer, cx), Some(1));
    }

    #[test]
    fn the_left_key_shows_the_image_before() {
        let mut cx = TestAppContext::single();
        let (viewer, cx) = open_viewer(3, &mut cx);
        cx.simulate_keystrokes("right right");

        cx.simulate_keystrokes("left");

        assert_eq!(shown_index(&viewer, cx), Some(1));
    }

    #[test]
    fn a_click_on_the_next_arrow_shows_the_next_image() {
        let mut cx = TestAppContext::single();
        let (viewer, cx) = open_viewer(3, &mut cx);

        // The arrow lies in the middle of the right edge of the room between the bars.
        cx.simulate_click(point(px(1156.), px(388.)), Modifiers::none());

        let is_open = viewer.read_with(cx, |viewer, _| viewer.is_open);
        assert_eq!((shown_index(&viewer, cx), is_open), (Some(1), true));
    }

    #[test]
    fn the_left_key_on_the_first_image_stays_on_it() {
        let mut cx = TestAppContext::single();
        let (viewer, cx) = open_viewer(3, &mut cx);

        cx.simulate_keystrokes("left");

        assert_eq!(shown_index(&viewer, cx), Some(0));
    }
}
