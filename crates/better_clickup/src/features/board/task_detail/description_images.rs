//! The images laid in the description of a Task, under its text, as ClickUp shows them: each as
//! wide as the description allows, up to its own size. A tall one is cut short, fading out, until
//! it is expanded, and collapses back; each change of height eases. An image shimmers while it
//! loads and fades in; a click on it views it whole, over the window, among the other images of
//! the Task.
//!
//! The address the Markdown of a description names is not signed, and leads to the sign-in of
//! ClickUp: an image ClickUp keeps for the Task is read from the signed address of the Attachment
//! of the same file, once the Attachments of the Task are read.

use std::sync::Arc;

use clickup::Attachment;
use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, RenderImage, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, canvas, div, img,
    linear_color_stop, linear_gradient, px, rgb,
};

use crate::components::{HoverSurface, Shimmer};
use crate::features::board::card_cover::{Cover, unavailable};
use crate::features::board::column::attachments_request;
use crate::features::board::image_viewer::ImageViewer;
use crate::features::board::state::{AttachmentReads, Board};
use crate::theme::metrics::{RADIUS_CARD, RADIUS_SMALL};
use crate::theme::motion::{SLIDE, eased, fade_in};
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// How tall an image is cut short to, until it is expanded.
const COLLAPSED_HEIGHT: f32 = 220.;
/// How much taller than that an image must be to be cut short: a little taller shows whole.
const COLLAPSE_SLACK: f32 = 40.;
/// How tall the fade over the bottom of a cut image is.
const FADE_HEIGHT: f32 = 72.;
const UNAVAILABLE_HEIGHT: f32 = 120.;
/// The width the shimmer of a loading image sweeps over before the room is measured.
const SHIMMER_WIDTH: f32 = 480.;
const GAP: f32 = 8.;
const TOGGLE_HEIGHT: f32 = 26.;
const TOGGLE_ICON_SIZE: f32 = 14.;

/// The images laid in one description.
#[derive(IntoElement)]
pub struct DescriptionImages {
    images: Vec<DescriptionImage>,
    /// The board that reads the Attachments of the Task, and the Task, while they were not asked
    /// for: a Task opened from the Command palette, whose card never showed.
    request: Option<(Entity<Board>, String)>,
}

impl DescriptionImages {
    /// The images `described` in the description of the Task `task_id`, as `board` knows its
    /// Attachments; none when it lays none.
    pub fn of(
        task_id: &str,
        described: &[Attachment],
        board: &Entity<Board>,
        cx: &App,
    ) -> Option<Self> {
        let reads = board.read(cx).attachments();
        let images: Vec<DescriptionImage> = described
            .iter()
            .filter_map(|image| DescriptionImage::new(task_id, image, board, reads))
            .collect();
        if images.is_empty() {
            return None;
        }
        let request = (!reads.is_asked(task_id)).then(|| (board.clone(), task_id.to_owned()));
        Some(Self { images, request })
    }
}

impl RenderOnce for DescriptionImages {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        v_flex().gap(px(GAP)).children(self.images).children(
            self.request
                .map(|(board, task_id)| attachments_request(board, task_id)),
        )
    }
}

/// Where an image laid in a description is read from.
#[derive(Debug, Clone, PartialEq)]
enum Source {
    /// Not known yet: the Attachments of its Task are being read.
    Waiting,
    Ready(Cover),
}

/// Where `image`, laid in a description, is read from: the signed address of the Attachment of
/// the same file among those `read`, which are `fresh` when read since the board opened, else
/// its own address, once there is nothing more to wait for. None for a file that is no image.
fn source(
    image: &Attachment,
    read: Option<&[Attachment]>,
    fresh: bool,
    waiting: bool,
) -> Option<Source> {
    let own = || Cover::of(std::slice::from_ref(image), true);
    let Some(read) = read else {
        return if waiting {
            image.is_image().then_some(Source::Waiting)
        } else {
            own().map(Source::Ready)
        };
    };
    read.iter()
        .find(|attachment| attachment.address() == image.address())
        .and_then(|attachment| Cover::of(std::slice::from_ref(attachment), fresh))
        .or_else(own)
        .map(Source::Ready)
}

/// One image of a description.
#[derive(IntoElement)]
struct DescriptionImage {
    id: ElementId,
    source: Source,
    /// The Task the image is laid in, whose images a click goes through.
    task_id: SharedString,
    board: Entity<Board>,
}

impl DescriptionImage {
    fn new(
        task_id: &str,
        image: &Attachment,
        board: &Entity<Board>,
        reads: &AttachmentReads,
    ) -> Option<Self> {
        let waiting = !reads.is_asked(task_id) || reads.is_pending(task_id);
        let source = source(image, reads.of(task_id), reads.is_fresh(task_id), waiting)?;
        let id = format!("description-{task_id}-image-{}", image.address());
        Some(Self {
            id: ElementId::Name(SharedString::from(id)),
            source,
            task_id: SharedString::from(task_id.to_owned()),
            board: board.clone(),
        })
    }
}

impl RenderOnce for DescriptionImage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The room the image may take, measured as it is laid out.
        let room = window.use_keyed_state((self.id.clone(), "room"), cx, |_, _| None::<f32>);
        let width = *room.read(cx);
        let content = match self.source {
            Source::Waiting => loading(width),
            Source::Ready(cover) => match cover.load_whole(window, cx) {
                None => loading(width),
                Some(Ok(image)) => {
                    let waited =
                        window.use_keyed_state((self.id.clone(), "waited"), cx, |_, _| false);
                    let viewed = Viewed {
                        task_id: self.task_id,
                        board: self.board,
                        image_id: cover.image_id().clone(),
                    };
                    shown(&self.id, image, viewed, *waited.read(cx), width, window, cx)
                }
                Some(Err(_)) => unavailable()
                    .h(px(UNAVAILABLE_HEIGHT))
                    .rounded(px(RADIUS_CARD))
                    .bg(rgb(colors().border_soft))
                    .into_any_element(),
            },
        };
        div()
            .relative()
            .w_full()
            .child(content)
            .child(room_probe(room))
    }
}

/// The shimmer of an image that loads, as tall as a cut image.
fn loading(width: Option<f32>) -> AnyElement {
    Shimmer::new(width.unwrap_or(SHIMMER_WIDTH))
        .w_full()
        .h(px(COLLAPSED_HEIGHT))
        .rounded(px(RADIUS_CARD))
        .into_any_element()
}

/// How an image of `full` height is shown: cut short to its collapsed height unless
/// `expanded`, whole when it is not much taller than that.
fn shown_height(full: f32, expanded: bool) -> f32 {
    if expanded || !is_collapsible(full) {
        full
    } else {
        COLLAPSED_HEIGHT
    }
}

fn is_collapsible(full: f32) -> bool {
    full > COLLAPSED_HEIGHT + COLLAPSE_SLACK
}

/// What a click on an image views: the image `image_id` among those of the Task `task_id`.
struct Viewed {
    task_id: SharedString,
    board: Entity<Board>,
    image_id: SharedString,
}

/// `image`, as wide as `room` allows up to its own size, cut short until expanded, over the
/// button that expands or collapses it. It fades in when the description `waited` for it.
fn shown(
    id: &ElementId,
    image: Arc<RenderImage>,
    viewed: Viewed,
    waited: bool,
    room: Option<f32>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let size = image.size(0);
    let scale = window.scale_factor().max(1.);
    let natural_width = (size.width.0.max(1) as f32) / scale;
    let shape = size.height.0.max(1) as f32 / size.width.0.max(1) as f32;
    let width = room.map_or(natural_width, |room| room.min(natural_width));
    let full = width * shape;
    let expanded = window.use_keyed_state((id.clone(), "expanded"), cx, |_, _| false);
    let height = transition(
        (id.clone(), "height"),
        shown_height(full, *expanded.read(cx)),
        eased(SLIDE),
        window,
        cx,
    );
    let picture = img(image)
        .w(px(width))
        .h(px(full))
        .object_fit(ObjectFit::Cover);
    let picture = if waited {
        fade_in(picture, (id.clone(), "fade")).into_any_element()
    } else {
        picture.into_any_element()
    };
    // As faded as the image is cut: none once expanded.
    let cut = if is_collapsible(full) {
        ((full - height) / (full - COLLAPSED_HEIGHT)).clamp(0., 1.)
    } else {
        0.
    };
    let frame = div()
        .id(id.clone())
        .relative()
        .w(px(width))
        .h(px(height))
        .overflow_hidden()
        .rounded(px(RADIUS_CARD))
        .bg(rgb(colors().border_soft))
        .cursor_pointer()
        .on_click(move |_, window, cx| {
            let Viewed {
                task_id,
                board,
                image_id,
            } = &viewed;
            ImageViewer::view_task_image(board, task_id, image_id, window, cx);
        })
        .child(picture)
        .when(cut > 0., |frame| frame.child(fade(cut)));
    v_flex()
        .gap(px(GAP))
        .w(px(width))
        .child(frame)
        .when(is_collapsible(full), |image| {
            image.child(
                h_flex()
                    .justify_center()
                    .child(toggle(id, &expanded, *expanded.read(cx))),
            )
        })
        .into_any_element()
}

/// The fade over the bottom of a cut image into the surface under it, as strong as `cut`.
fn fade(cut: f32) -> Div {
    let surface: Hsla = rgb(colors().surface).into();
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(px(FADE_HEIGHT))
        .opacity(cut)
        .bg(linear_gradient(
            180.,
            linear_color_stop(surface.opacity(0.), 0.),
            linear_color_stop(surface, 1.),
        ))
}

/// The button that expands a cut image, or collapses an expanded one.
fn toggle(id: &ElementId, expanded: &Entity<bool>, is_expanded: bool) -> HoverSurface {
    let (icon, label) = if is_expanded {
        (IconName::ChevronUp, "Collapse")
    } else {
        (IconName::ChevronDown, "Expand")
    };
    let expanded = expanded.clone();
    HoverSurface::new((id.clone(), "toggle"), px(RADIUS_SMALL))
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(TOGGLE_HEIGHT))
        .px(px(10.))
        .border_1()
        .border_color(rgb(colors().border))
        .rounded(px(RADIUS_SMALL))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .child(Icon::new(icon).size(px(TOGGLE_ICON_SIZE)))
        .child(label)
        .on_click(move |_, _, cx| {
            expanded.update(cx, |expanded, cx| {
                *expanded = !*expanded;
                cx.notify();
            });
        })
}

/// An element of no paint, laid over the room of an image, which notes its width and draws the
/// description again when it changed.
fn room_probe(room: Entity<Option<f32>>) -> impl IntoElement {
    canvas(
        move |bounds, _, cx| {
            let width = f32::from(bounds.size.width);
            if *room.read(cx) != Some(width) {
                // Deferred: the view is not notified while it draws.
                let room = room.clone();
                cx.defer(move |cx| {
                    room.update(cx, |room, cx| {
                        *room = Some(width);
                        cx.notify();
                    });
                });
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attachment(url: &str) -> Attachment {
        Attachment::linked(url)
    }

    const DESCRIBED: &str = "https://t1.p.clickup-attachments.com/t1/a1/image.png";
    const SIGNED: &str = "https://t1.p.clickup-attachments.com/t1/a1/image.png?authz_token=x";

    fn cover_of(url: &str, fresh: bool) -> Option<Source> {
        Cover::of(&[attachment(url)], fresh).map(Source::Ready)
    }

    #[test]
    fn an_image_of_the_task_is_read_from_the_signed_address_of_its_attachment() {
        let read = [attachment(SIGNED)];

        let found = source(&attachment(DESCRIBED), Some(&read), true, false);

        assert_eq!(found, cover_of(SIGNED, true));
    }

    #[test]
    fn an_image_waits_while_the_attachments_of_its_task_are_read() {
        let found = source(&attachment(DESCRIBED), None, false, true);

        assert_eq!(found, Some(Source::Waiting));
    }

    #[test]
    fn an_image_the_task_does_not_keep_is_read_from_its_own_address() {
        let elsewhere = "https://images.example/shot.png";

        let found = source(&attachment(elsewhere), Some(&[]), true, false);

        assert_eq!(found, cover_of(elsewhere, true));
    }

    #[test]
    fn a_file_that_is_no_image_shows_nothing() {
        let found = source(
            &attachment("https://files.example/notes.pdf"),
            None,
            false,
            true,
        );

        assert_eq!(found, None);
    }

    #[test]
    fn a_tall_image_is_cut_short_until_expanded() {
        assert_eq!(shown_height(900., false), COLLAPSED_HEIGHT);
        assert_eq!(shown_height(900., true), 900.);
    }

    #[test]
    fn an_image_a_little_taller_than_the_cut_shows_whole() {
        assert_eq!(
            shown_height(COLLAPSED_HEIGHT + 10., false),
            COLLAPSED_HEIGHT + 10.
        );
    }
}
