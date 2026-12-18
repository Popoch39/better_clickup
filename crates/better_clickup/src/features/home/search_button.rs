//! The "Search or jump to…" button of the header of Home, which opens the Command palette and
//! shows the shortcut that does the same. A view of its own, cached by Home: its edge easing
//! under the pointer draws it again and nothing else.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{
    Context, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window, div, px, rgb,
};

use crate::components::{KeyCap, PointerState};
use crate::features::command_palette::{Toggle, shortcut_label};
use crate::theme::metrics::RADIUS_CARD;
use crate::theme::motion::{ease_control, rise_in};
use crate::theme::palette::colors;

const WIDTH: f32 = 280.;
const HEIGHT: f32 = 40.;
const ICON_SIZE: f32 = 16.;

pub struct SearchButton {
    id: ElementId,
}

impl SearchButton {
    pub fn new() -> Self {
        Self {
            id: ElementId::from("home-search"),
        }
    }

    /// Where the button lies in the header. A cached view is laid out from this style, not
    /// from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .flex_none()
            .w(px(WIDTH))
            .h(px(HEIGHT))
    }
}

impl Render for SearchButton {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let edge_target: Hsla = if pointer.hovered(cx) {
            rgb(colors().border_strong).into()
        } else {
            rgb(colors().border).into()
        };
        let fill_target: Hsla = if pointer.pressed(cx) {
            rgb(colors().background).into()
        } else {
            rgb(colors().surface).into()
        };
        let edge = ease_control((self.id.clone(), "edge"), edge_target, window, cx);
        let fill = ease_control((self.id.clone(), "fill"), fill_target, window, cx);
        let button = pointer
            .attach(div().id(self.id.clone()))
            .size_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(12.))
            .pr(px(8.))
            .rounded(px(RADIUS_CARD))
            .bg(fill)
            .border_1()
            .border_color(edge)
            .text_color(rgb(colors().muted))
            .cursor_pointer()
            .on_click(|_, window, cx| window.dispatch_action(Box::new(Toggle), cx))
            .child(Icon::new(IconName::Search).size(px(ICON_SIZE)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child("Search or jump to\u{2026}"),
            )
            .child(KeyCap::new(shortcut_label(cx)).px(px(6.)));
        rise_in(div().size_full().child(button), "home-search-in")
    }
}
