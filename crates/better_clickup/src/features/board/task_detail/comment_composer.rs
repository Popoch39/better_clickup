//! Where the user writes a Comment on the Task the drawer or the sheet shows, or a reply at the
//! end of a thread, as the Spatial composer: a field that takes an accent edge and glow while it
//! has the focus, and the button that posts it. Enter posts, Shift+Enter starts a new line. A
//! Comment or a reply ClickUp refused comes back here to edit, as long as nothing else was
//! written meanwhile; opening another Task clears the draft. The reply composer takes the
//! keyboard as the user starts replying, and Escape leaves it.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, Focusable as _, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, actions, div, px, rgb,
};

use crate::components::{HoverSurface, focus_glow};
use crate::features::board::state::{
    Board, CommentNotPosted, CommentsState, ReplyNotPosted, ReplyStarted, TaskOpened,
};
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE};

actions!(comment_composer, [LeaveReply]);

/// The key context of the reply composer, where Escape leaves the thread rather than closing the
/// drawer or the sheet.
const REPLY_KEY_CONTEXT: &str = "ReplyComposer";
const RADIUS: f32 = 14.;
const PADDING: f32 = 10.;
const MAX_ROWS: usize = 10;
const SEND_HEIGHT: f32 = 32.;
const SEND_RADIUS: f32 = 9.;
const SEND_ICON_SIZE: f32 = 14.;
/// How faded the button is while there is nothing to post.
const IDLE_SEND_OPACITY: f32 = 0.4;

/// Escape leaves the thread replied in, from its composer.
pub fn bind_comment_composer_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(
        "escape",
        LeaveReply,
        Some(REPLY_KEY_CONTEXT),
    )]);
}

/// What a composer writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Writing {
    /// A Comment on the Task shown.
    Comment,
    /// A reply in the thread the user replies in.
    Reply,
}

impl Writing {
    fn min_rows(self) -> usize {
        match self {
            Self::Comment => 2,
            Self::Reply => 1,
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Comment => "Write a comment\u{2026}",
            Self::Reply => "Write a reply\u{2026}",
        }
    }

    /// What names the elements of the composer apart from those of the other.
    fn id(self, part: &str) -> SharedString {
        match self {
            Self::Comment => format!("comment-composer-{part}").into(),
            Self::Reply => format!("reply-composer-{part}").into(),
        }
    }

    fn send_label(self) -> &'static str {
        match self {
            Self::Comment => "Comment",
            Self::Reply => "Reply",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Comment => "Enter to post \u{b7} Shift+Enter for a new line",
            Self::Reply => "Enter to reply \u{b7} Esc to leave",
        }
    }
}

pub struct CommentComposer {
    board: Entity<Board>,
    writing: Writing,
    text: Entity<TextareaState>,
    /// The Comment whose thread the draft of a reply is written in.
    thread: Option<String>,
    /// Whether the field is to take the keyboard as it next draws: the user started replying.
    focus_pending: bool,
    _subscriptions: Vec<Subscription>,
}

impl CommentComposer {
    /// The composer of a Comment on the Task shown.
    pub fn new(board: Entity<Board>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut composer = Self::writing(Writing::Comment, board, window, cx);
        let refused = cx.subscribe_in(&composer.board, window, Self::take_back_comment);
        composer._subscriptions.push(refused);
        composer
    }

    /// The composer of a reply, at the end of the thread the user replies in.
    pub fn for_replies(board: Entity<Board>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut composer = Self::writing(Writing::Reply, board, window, cx);
        let refused = cx.subscribe_in(&composer.board, window, Self::take_back_reply);
        let started = cx.subscribe_in(&composer.board, window, Self::start_reply);
        composer._subscriptions.extend([refused, started]);
        composer
    }

    fn writing(
        writing: Writing,
        board: Entity<Board>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(writing.min_rows(), MAX_ROWS)
                .submit_on_enter(true)
                .placeholder(writing.placeholder())
        });
        let typed = cx.subscribe_in(&text, window, |composer, _, event, window, cx| {
            match event {
                InputEvent::PressEnter { shift: false, .. } => composer.post(window, cx),
                // The button and the edge follow what is written and the focus.
                InputEvent::Change | InputEvent::Focus | InputEvent::Blur => cx.notify(),
                InputEvent::PressEnter { .. } => {}
            }
        });
        // A draft belongs to the Task it was written on: another Task starts blank.
        let opened = cx.subscribe_in(&board, window, |composer, _, _: &TaskOpened, window, cx| {
            composer.clear(window, cx);
        });
        Self {
            board,
            writing,
            text,
            thread: None,
            focus_pending: false,
            _subscriptions: vec![typed, opened],
        }
    }

    /// Posts what is written, and empties the field once the board took it.
    fn post(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text.read(cx).value();
        let posted = self.board.update(cx, |board, cx| match self.writing {
            Writing::Comment => board.post_comment(&text, cx),
            Writing::Reply => board.post_reply(&text, cx),
        });
        if posted {
            self.clear(window, cx);
        }
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.text
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    /// Gives back `text` to edit, unless something else was written since.
    fn give_back(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.text.read(cx).value().trim().is_empty() {
            let text = text.to_owned();
            self.text
                .update(cx, |state, cx| state.set_value(text, window, cx));
            cx.notify();
        }
    }

    /// Gives back a Comment ClickUp refused, while its Task shows.
    fn take_back_comment(
        &mut self,
        _: &Entity<Board>,
        refused: &CommentNotPosted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.board.read(cx).selected_task_id() == Some(refused.task_id.as_str()) {
            self.give_back(&refused.text, window, cx);
        }
    }

    /// Gives back a reply ClickUp refused, while the user replies in its thread.
    fn take_back_reply(
        &mut self,
        _: &Entity<Board>,
        refused: &ReplyNotPosted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.board.read(cx).replying_to() == Some(refused.comment_id.as_str()) {
            self.give_back(&refused.text, window, cx);
        }
    }

    /// Takes the keyboard as the user starts replying; a draft of another thread is dropped.
    fn start_reply(
        &mut self,
        _: &Entity<Board>,
        started: &ReplyStarted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.thread.as_deref() != Some(started.comment_id.as_str()) {
            self.thread = Some(started.comment_id.clone());
            self.clear(window, cx);
        }
        // Both the drawer and the sheet keep a composer: the one drawn takes the keyboard.
        self.focus_pending = true;
        cx.notify();
    }

    /// Whether there is something to post, and Comments or replies to post it after.
    fn can_post(&self, cx: &Context<Self>) -> bool {
        let board = self.board.read(cx);
        let loaded = match self.writing {
            Writing::Comment => matches!(board.comments(), CommentsState::Loaded(_)),
            Writing::Reply => board.can_reply(),
        };
        loaded && !self.text.read(cx).value().trim().is_empty()
    }

    /// Gives the field the keyboard once it is drawn, when the user just started replying.
    fn take_pending_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.focus_pending) {
            return;
        }
        let field = self.text.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| field.focus(window, cx));
    }
}

impl Render for CommentComposer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.take_pending_focus(window, cx);
        let writing = self.writing;
        let focused = self.text.read(cx).focus_handle(cx).is_focused(window);
        let edge_target: Hsla = rgb(if focused {
            colors().accent
        } else {
            colors().border
        })
        .into();
        let edge = ease_control(writing.id("edge"), edge_target, window, cx);
        let glow = ease_control(
            writing.id("glow"),
            if focused { 1. } else { 0. },
            window,
            cx,
        );
        let can_post = self.can_post(cx);
        let field = Textarea::new(&self.text)
            .appearance(false)
            .aria_label(writing.placeholder().trim_end_matches('\u{2026}'));
        let board = self.board.clone();
        v_flex()
            .id(writing.id("frame"))
            .relative()
            .gap(px(8.))
            .p(px(PADDING))
            .rounded(px(RADIUS))
            .border_1()
            .border_color(edge)
            .bg(rgb(colors().surface))
            .text_size(px(TEXT_SIZE))
            .when(writing == Writing::Reply, |frame| {
                frame
                    .key_context(REPLY_KEY_CONTEXT)
                    .on_action(move |_: &LeaveReply, _, cx| {
                        board.update(cx, |board, cx| board.stop_replying(cx));
                    })
            })
            .child(field)
            .child(footer(writing, self.send_button(can_post, window, cx)))
            .when(glow > 0., |composer| {
                composer.child(focus_glow(glow, RADIUS))
            })
    }
}

impl CommentComposer {
    /// The ink button that posts, faded while there is nothing to post.
    fn send_button(
        &self,
        can_post: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> HoverSurface {
        let writing = self.writing;
        let opacity = ease_control(
            writing.id("send"),
            if can_post { 1. } else { IDLE_SEND_OPACITY },
            window,
            cx,
        );
        let composer = cx.entity().downgrade();
        HoverSurface::new(writing.id("send"), px(SEND_RADIUS))
            .ink(true)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(SEND_HEIGHT))
            .px(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .opacity(opacity)
            .child(writing.send_label())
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
fn footer(writing: Writing, send: HoverSurface) -> gpui_kit::Div {
    let hint = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(writing.hint());
    h_flex().items_center().gap(px(8.)).child(hint).child(send)
}
