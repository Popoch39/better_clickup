//! Where the user writes a Comment on the Task the drawer or the sheet shows, as the Spatial
//! composer: a field that takes an accent edge and glow while it has the focus, and the button
//! that posts it. Enter posts, Shift+Enter starts a new line. A Comment ClickUp refused comes
//! back here to edit, as long as nothing else was written meanwhile; opening another Task clears
//! the draft.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, BoxShadow, Context, Entity, Focusable as _, FontWeight, Hsla, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, div, px, rgb,
};

use crate::components::HoverSurface;
use crate::features::board::state::{Board, CommentNotPosted, CommentsState, TaskOpened};
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE};

const RADIUS: f32 = 14.;
const PADDING: f32 = 10.;
const MIN_ROWS: usize = 2;
const MAX_ROWS: usize = 10;
const SEND_HEIGHT: f32 = 32.;
const SEND_RADIUS: f32 = 9.;
const SEND_ICON_SIZE: f32 = 14.;
/// The accent glow around the focused composer: this wide, this strong at full focus.
const GLOW_WIDTH: f32 = 3.;
const GLOW_OPACITY: f32 = 0.15;
/// How faded the button is while there is nothing to post.
const IDLE_SEND_OPACITY: f32 = 0.4;

pub struct CommentComposer {
    board: Entity<Board>,
    text: Entity<TextareaState>,
    _subscriptions: [Subscription; 3],
}

impl CommentComposer {
    pub fn new(board: Entity<Board>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(MIN_ROWS, MAX_ROWS)
                .submit_on_enter(true)
                .placeholder("Write a comment\u{2026}")
        });
        let typed = cx.subscribe_in(&text, window, |composer, _, event, window, cx| {
            match event {
                InputEvent::PressEnter { shift: false, .. } => composer.post(window, cx),
                // The button and the edge follow what is written and the focus.
                InputEvent::Change | InputEvent::Focus | InputEvent::Blur => cx.notify(),
                InputEvent::PressEnter { .. } => {}
            }
        });
        let refused = cx.subscribe_in(&board, window, Self::take_back);
        // A draft belongs to the Task it was written on: another Task starts blank.
        let opened = cx.subscribe_in(&board, window, |composer, _, _: &TaskOpened, window, cx| {
            composer
                .text
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
        });
        Self {
            board,
            text,
            _subscriptions: [typed, refused, opened],
        }
    }

    /// Posts what is written, and empties the field once the board took it.
    fn post(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text.read(cx).value();
        let posted = self
            .board
            .update(cx, |board, cx| board.post_comment(&text, cx));
        if posted {
            self.text
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
        }
    }

    /// Gives back a Comment ClickUp refused, unless something else was written since.
    fn take_back(
        &mut self,
        _: &Entity<Board>,
        refused: &CommentNotPosted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self.board.read(cx).selected_task_id() == Some(refused.task_id.as_str());
        if shown && self.text.read(cx).value().trim().is_empty() {
            let text = refused.text.clone();
            self.text
                .update(cx, |state, cx| state.set_value(text, window, cx));
            cx.notify();
        }
    }

    /// Whether there is something to post, and Comments to post it after.
    fn can_post(&self, cx: &Context<Self>) -> bool {
        let loaded = matches!(self.board.read(cx).comments(), CommentsState::Loaded(_));
        loaded && !self.text.read(cx).value().trim().is_empty()
    }
}

impl Render for CommentComposer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.text.read(cx).focus_handle(cx).is_focused(window);
        let edge_target: Hsla = rgb(if focused {
            colors().accent
        } else {
            colors().border
        })
        .into();
        let edge = ease_control("comment-composer-edge", edge_target, window, cx);
        let glow = ease_control(
            "comment-composer-glow",
            if focused { 1. } else { 0. },
            window,
            cx,
        );
        let can_post = self.can_post(cx);
        let field = Textarea::new(&self.text)
            .appearance(false)
            .aria_label("Write a comment");
        v_flex()
            .gap(px(8.))
            .p(px(PADDING))
            .rounded(px(RADIUS))
            .border_1()
            .border_color(edge)
            .bg(rgb(colors().surface))
            .when(glow > 0., |composer| composer.shadow(focus_glow(glow)))
            .text_size(px(TEXT_SIZE))
            .child(field)
            .child(footer(self.send_button(can_post, window, cx)))
    }
}

impl CommentComposer {
    /// The ink button that posts the Comment, faded while there is nothing to post.
    fn send_button(
        &self,
        can_post: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> HoverSurface {
        let opacity = ease_control(
            "comment-composer-send",
            if can_post { 1. } else { IDLE_SEND_OPACITY },
            window,
            cx,
        );
        let composer = cx.entity().downgrade();
        HoverSurface::new("comment-composer-send", px(SEND_RADIUS))
            .ink(true)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(SEND_HEIGHT))
            .px(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .opacity(opacity)
            .child("Comment")
            .child(Icon::new(IconName::ArrowRight).size(px(SEND_ICON_SIZE)))
            .when(can_post, |button| {
                button.on_click(move |_, window, cx| {
                    composer
                        .update(cx, |composer, cx| composer.post(window, cx))
                        .ok();
                })
            })
    }
}

/// The hint on how to post, then the button.
fn footer(send: HoverSurface) -> gpui_kit::Div {
    let hint = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child("Enter to post \u{b7} Shift+Enter for a new line");
    h_flex().items_center().gap(px(8.)).child(hint).child(send)
}

/// The accent glow of the focused composer, `strength` of the way in.
fn focus_glow(strength: f32) -> Vec<BoxShadow> {
    let accent: Hsla = rgb(colors().accent).into();
    vec![
        BoxShadow::new(px(0.), px(0.), accent.opacity(GLOW_OPACITY * strength))
            .spread_radius(px(GLOW_WIDTH)),
    ]
}
