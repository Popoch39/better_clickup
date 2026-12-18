//! What both views of the open List show once the Filter keeps none of its Tasks: that nothing
//! matches, and a button that clears the Filter. It rises in as the Filter leaves the last Task
//! out, and fades away as soon as it keeps one again. Laid over the place of the Tasks, it takes
//! the pointer only on its button, and is centred in the room the dock leaves above it.

use gpui_kit::assets::IconName;
use gpui_kit::base::Presence;
use gpui_kit::{
    App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _,
    Window, div, px,
};

use super::dock::DOCK_CLEARANCE;
use crate::components::{Button, ButtonKind, EmptyState};
use crate::session::Filter;
use crate::theme::motion::{self, LEAVE};

/// How far below its place the message starts as it rises in, in logical pixels.
const RISE: f32 = 8.;

#[derive(IntoElement)]
pub struct FilterEmpty {
    /// Keys the motion of the message and names its button, one per view: both views are drawn
    /// at once while the dock switches between them.
    id: &'static str,
    filter: Entity<Filter>,
    /// Whether the Filter keeps no Task.
    shown: bool,
}

impl FilterEmpty {
    pub fn new(id: &'static str, filter: &Entity<Filter>, shown: bool) -> Self {
        Self {
            id,
            filter: filter.clone(),
            shown,
        }
    }
}

impl RenderOnce for FilterEmpty {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let presence = Presence::new(self.id, self.shown)
            .transition(motion::eased(LEAVE))
            .sample(window, cx);
        let layer = div().absolute().inset_0().pb(px(DOCK_CLEARANCE));
        if !presence.should_render() {
            return layer;
        }
        let progress = presence.progress;
        layer.child(
            div()
                .size_full()
                .relative()
                .top(px(RISE * (1. - progress)))
                .opacity(progress)
                .child(message(self.id, self.filter)),
        )
    }
}

/// "No tasks match this filter", and the button that clears `filter`, named `id`.
fn message(id: &'static str, filter: Entity<Filter>) -> EmptyState {
    let clear = Button::new(id, ButtonKind::Outline, "Clear filter").on_click(move |_, _, cx| {
        filter.update(cx, |filter, cx| {
            if filter.clear() {
                cx.notify();
            }
        });
    });
    EmptyState::new(
        IconName::SearchX,
        "No tasks match this filter",
        "Try another search, or clear the filter to see every task.",
    )
    .action(div().debug_selector(move || id.to_owned()).child(clear))
}
