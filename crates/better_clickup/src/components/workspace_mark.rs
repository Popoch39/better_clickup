//! The square that stands for a Workspace: its avatar, or its initial on ink.

use clickup::Workspace;
use gpui_kit::{
    App, Div, FontWeight, IntoElement, ObjectFit, ParentElement as _, RenderOnce, SharedString,
    SharedUri, Styled as _, StyledImage as _, Window, div, img, px, rgb,
};

use crate::format::initial;
use crate::services::{AvatarLoader, AvatarSource};
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;

/// The side of the square, its radius and the size of its initial, in logical pixels.
struct Shape {
    side: f32,
    radius: f32,
    initial_size: f32,
}

/// The mark of the Workspace selector.
const REGULAR: Shape = Shape {
    side: 26.,
    radius: 8.,
    initial_size: 13.,
};
/// The mark of a row among others, the size of a Space marker.
const SMALL: Shape = Shape {
    side: 20.,
    radius: 6.,
    initial_size: 11.,
};

/// The initial stands in the square until the avatar has loaded, then the avatar fades in in its
/// place. Never both: the edge of the initial's fill would show through the anti-aliased edge of
/// the avatar as a light fringe.
#[derive(IntoElement)]
pub struct WorkspaceMark {
    initial: SharedString,
    avatar_url: Option<SharedUri>,
    shape: Shape,
}

impl WorkspaceMark {
    pub fn new(workspace: &Workspace) -> Self {
        Self {
            initial: initial(&workspace.name),
            avatar_url: workspace.avatar_url.clone().map(SharedUri::from),
            shape: REGULAR,
        }
    }

    /// The size of a Space marker, for a row among others.
    pub fn small(mut self) -> Self {
        self.shape = SMALL;
        self
    }
}

impl RenderOnce for WorkspaceMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Shape { side, radius, .. } = self.shape;
        let pixel_side = (side * window.scale_factor()).ceil() as u32;
        // gpui loads the image off the UI thread and draws the view again once it has it.
        let avatar = self
            .avatar_url
            .and_then(|uri| {
                window.use_asset::<AvatarLoader>(
                    &AvatarSource {
                        uri,
                        side: pixel_side,
                    },
                    cx,
                )
            })
            .and_then(Result::ok);
        let mark = div().flex_none().size(px(side));
        match avatar {
            Some(avatar) => {
                let avatar = img(avatar)
                    .size_full()
                    .rounded(px(radius))
                    .object_fit(ObjectFit::Cover);
                mark.child(fade_in(avatar, "avatar"))
            }
            None => mark.child(initial_mark(self.initial, &self.shape)),
        }
    }
}

/// The initial of the Workspace on ink, filling the square.
fn initial_mark(initial: SharedString, shape: &Shape) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size_full()
        .rounded(px(shape.radius))
        .bg(rgb(colors().ink))
        .text_color(rgb(colors().surface))
        .display_font()
        .font_weight(FontWeight::BOLD)
        .text_size(px(shape.initial_size))
        .child(initial)
}
