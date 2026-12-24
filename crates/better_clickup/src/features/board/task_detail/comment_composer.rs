//! Where the user writes a Comment on the Task the drawer or the sheet shows, or a reply at the
//! end of a thread, as the Spatial composer: a field that takes an accent edge and glow while it
//! has the focus, and the button that posts it. Enter posts, Shift+Enter starts a new line. A
//! Comment or a reply ClickUp refused comes back here to edit, as long as nothing else was
//! written meanwhile; opening another Task clears the draft. The reply composer takes the
//! keyboard as the user starts replying, and Escape leaves it. Typing "@" opens the Mention
//! picker under the "@"; a picked Mention shows as a token and is posted with the text. The
//! paperclip of the composer of a Comment attaches files to the Task.

use clickup::CommentBody;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{
    Enter, Escape, InlineTokenContext, InputEvent, MoveDown, MoveUp, Textarea, TextareaState,
};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, Focusable as _, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Pixels, Point, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, actions,
    anchored, deferred, div, point, px, rgb,
};

use super::mention_picker::{
    Choice, Choices, MentionPanel, MentionPicked, TypedMention, body_of, content_of,
};
use super::popover_surface::sized_panel;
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
const ATTACH_SIDE: f32 = 32.;
const ATTACH_ICON_SIZE: f32 = 16.;
/// Names the paperclip to the tests that click it.
pub const ATTACH_SELECTOR: &str = "comment-composer-attach";
/// How faded the button is while there is nothing to post.
const IDLE_SEND_OPACITY: f32 = 0.4;
/// How far the Mention picker sits from the "@" it opens under.
const PICKER_OFFSET: f32 = 4.;
/// The room the Mention picker keeps from the edges of the window.
const PICKER_MARGIN: f32 = 8.;
/// How strongly the accent tints the ground of a Mention token, and of one selected.
const TOKEN_TINT: f32 = 0.12;
const SELECTED_TOKEN_TINT: f32 = 0.28;
const TOKEN_RADIUS: f32 = 5.;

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
            Self::Comment => "Write a comment\u{2026} @ to mention",
            Self::Reply => "Write a reply\u{2026} @ to mention",
        }
    }

    /// What the field is called for assistive technologies.
    fn label(self) -> &'static str {
        match self {
            Self::Comment => "Write a comment",
            Self::Reply => "Write a reply",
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
    /// The Mention picker, open while a Mention is typed.
    picker: Entity<MentionPanel>,
    /// The Mention typed at the caret, while the picker follows it.
    typed: Option<TypedMention>,
    /// Where the "@" whose picker Escape closed sits: it stays plain text.
    dismissed_at: Option<usize>,
    /// Where the picker opens, in the window: under the "@", as last drawn.
    picker_anchor: Option<Point<Pixels>>,
    /// Offers the members again as they load, while the picker is open.
    _members_followed: Option<Subscription>,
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
                InputEvent::Change => {
                    composer.follow_typing(cx);
                    cx.notify();
                }
                InputEvent::Blur => {
                    composer.close_picker(cx);
                    cx.notify();
                }
                InputEvent::Focus => cx.notify(),
                InputEvent::PressEnter { .. } => {}
            }
        });
        let picker = cx.new(|_| MentionPanel::new());
        let picked = cx.subscribe_in(
            &picker,
            window,
            |composer, _, picked: &MentionPicked, window, cx| {
                composer.pick(&picked.0, window, cx);
            },
        );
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
            picker,
            typed: None,
            dismissed_at: None,
            picker_anchor: None,
            _members_followed: None,
            _subscriptions: vec![typed, opened, picked],
        }
    }

    /// Posts what is written, and empties the field once the board took it.
    fn post(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let body = body_of(&self.text.read(cx).content());
        let posted = self.board.update(cx, |board, cx| match self.writing {
            Writing::Comment => board.post_comment(&body, cx),
            Writing::Reply => board.post_reply(&body, cx),
        });
        if posted {
            self.clear(window, cx);
        }
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.text
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.close_picker(cx);
        cx.notify();
    }

    /// Gives back `body` to edit, its Mentions as tokens, unless something else was written
    /// since.
    fn give_back(&mut self, body: &CommentBody, window: &mut Window, cx: &mut Context<Self>) {
        if self.text.read(cx).value().trim().is_empty() {
            let content = content_of(body);
            self.text
                .update(cx, |state, cx| state.set_value(content, window, cx));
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
            self.give_back(&refused.body, window, cx);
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
            self.give_back(&refused.body, window, cx);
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
            .aria_label(writing.label())
            .token(|token, _, _| mention_token(token));
        let picker = self.picker_popover(cx);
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
            .capture_action(cx.listener(Self::on_move_up))
            .capture_action(cx.listener(Self::on_move_down))
            .capture_action(cx.listener(Self::on_enter))
            .capture_action(cx.listener(Self::on_escape))
            .when(writing == Writing::Reply, |frame| {
                frame
                    .key_context(REPLY_KEY_CONTEXT)
                    .on_action(move |_: &LeaveReply, _, cx| {
                        board.update(cx, |board, cx| board.stop_replying(cx));
                    })
            })
            .child(field)
            .child(footer(
                self.attach_button(cx),
                self.hint(cx),
                self.send_button(can_post, window, cx),
            ))
            .when(glow > 0., |composer| {
                composer.child(focus_glow(glow, RADIUS))
            })
            .children(picker)
    }
}

/// The Mention picker: what opens it as the user types, what it offers, and how a pick or the
/// keys that drive it change the field.
impl CommentComposer {
    /// Opens the picker on the Mention typed at the caret, narrows it as the query changes, and
    /// closes it once no Mention is typed there any more.
    fn follow_typing(&mut self, cx: &mut Context<Self>) {
        let typed = self.typed_at_caret(cx);
        if typed.as_ref().map(|typed| typed.at) != self.dismissed_at {
            self.dismissed_at = None;
        }
        match typed.filter(|typed| Some(typed.at) != self.dismissed_at) {
            Some(typed) => self.offer(typed, cx),
            None => self.close_picker(cx),
        }
    }

    /// The Mention typed right before the caret, while nothing is selected.
    fn typed_at_caret(&self, cx: &App) -> Option<TypedMention> {
        let state = self.text.read(cx);
        let selection = state.selected_range();
        if !selection.is_empty() {
            return None;
        }
        let tokens: Vec<_> = state.tokens().iter().map(|span| span.range()).collect();
        TypedMention::at_caret(&state.value(), selection.end, &tokens)
    }

    /// Shows the choices `typed` keeps, opening the picker, and loading the members of the List,
    /// unless it is open already.
    fn offer(&mut self, typed: TypedMention, cx: &mut Context<Self>) {
        let opening = !self.picker.read(cx).is_open();
        if opening {
            self.board.update(cx, |board, cx| board.load_members(cx));
            self._members_followed = Some(cx.observe(&self.board, |composer, _, cx| {
                let choices = composer.choices(cx);
                composer
                    .picker
                    .update(cx, |picker, cx| picker.show(choices, cx));
            }));
        }
        self.typed = Some(typed);
        let choices = self.choices(cx);
        self.picker.update(cx, |picker, cx| {
            if opening {
                picker.open(choices, cx);
            } else {
                picker.show(choices, cx);
            }
        });
    }

    /// What the picker offers for the Mention typed: the members of the List, then the User
    /// groups of the Workspace.
    fn choices(&self, cx: &App) -> Choices {
        let query = self.typed.as_ref().map_or("", |typed| typed.query.as_str());
        let board = self.board.read(cx);
        Choices::of(board.members(), board.workspace_user_groups(), query)
    }

    fn close_picker(&mut self, cx: &mut Context<Self>) {
        self.typed = None;
        self._members_followed = None;
        self.picker.update(cx, |picker, cx| picker.close(cx));
    }

    /// Puts `choice` in place of the Mention typed, as a token followed by a space, and closes
    /// the picker.
    fn pick(&mut self, choice: &Choice, window: &mut Window, cx: &mut Context<Self>) {
        let Some(typed) = self.typed.clone() else {
            return;
        };
        let token = choice.token();
        self.text.update(cx, |state, cx| {
            let typed_range = typed.at..state.selected_range().end;
            if state
                .replace_range_with_token(typed_range, token, window, cx)
                .is_ok()
            {
                state.replace(" ", window, cx);
            }
        });
        self.close_picker(cx);
        cx.notify();
    }

    /// The picker under the "@" it follows, while it shows: open, or fading away.
    fn picker_popover(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let picker = self.picker.read(cx);
        if !picker.is_shown() {
            self.picker_anchor = None;
            return None;
        }
        let layout = picker.layout();
        // The "@" as last laid out: it stays where it is as the query grows after it.
        if let Some(typed) = &self.typed
            && let Some(at) = self.text.read(cx).range_to_bounds(&(typed.at..typed.at))
        {
            self.picker_anchor = Some(at.bottom_left() + point(px(0.), px(PICKER_OFFSET)));
        }
        let anchor = self.picker_anchor?;
        let popover = anchored()
            .position(anchor)
            .snap_to_window_with_margin(px(PICKER_MARGIN))
            .child(sized_panel(&self.picker, layout));
        Some(deferred(popover).with_priority(1))
    }

    fn on_move_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<Self>) {
        self.step_picker(-1, cx);
    }

    fn on_move_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<Self>) {
        self.step_picker(1, cx);
    }

    /// Moves the highlight of the open picker, rather than the caret.
    fn step_picker(&mut self, step: isize, cx: &mut Context<Self>) {
        if self.picker.read(cx).is_open() {
            cx.stop_propagation();
            self.picker.update(cx, |picker, cx| picker.step(step, cx));
        }
    }

    /// Enter picks the choice highlighted while the picker is open, rather than posting.
    fn on_enter(&mut self, action: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        let picker = self.picker.read(cx);
        if !picker.is_open() || action.secondary {
            return;
        }
        // With nobody to pick, Enter does what it does without the picker.
        let Some(choice) = picker.highlighted().cloned() else {
            return;
        };
        cx.stop_propagation();
        self.pick(&choice, window, cx);
    }

    /// Escape closes the open picker and keeps the "@" typed as text, rather than leaving.
    fn on_escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<Self>) {
        if !self.picker.read(cx).is_open() {
            return;
        }
        cx.stop_propagation();
        self.dismissed_at = self.typed.as_ref().map(|typed| typed.at);
        self.close_picker(cx);
        cx.notify();
    }
}

/// A picked Mention in the field: its name in the accent, on a light accent ground, stronger
/// while it is selected.
fn mention_token(token: &InlineTokenContext) -> impl IntoElement + use<> {
    let accent: Hsla = rgb(colors().accent).into();
    let tint = if token.is_selected() {
        SELECTED_TOKEN_TINT
    } else {
        TOKEN_TINT
    };
    div()
        .flex()
        .items_center()
        .h(token.line_height())
        .max_w(token.available_width())
        .px(px(2.))
        .rounded(px(TOKEN_RADIUS))
        .bg(accent.opacity(tint))
        .text_color(accent)
        .font_weight(FontWeight::MEDIUM)
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(token.token().label().clone()),
        )
}

impl CommentComposer {
    /// The paperclip that attaches files to the Task shown; a reply has none.
    fn attach_button(&self, cx: &App) -> Option<HoverSurface> {
        if self.writing == Writing::Reply {
            return None;
        }
        let task_id = self.board.read(cx).selected_task_id()?.to_owned();
        let board = self.board.clone();
        let button = HoverSurface::new(self.writing.id("attach"), px(SEND_RADIUS))
            .debug_selector(|| ATTACH_SELECTOR.to_owned())
            .aria_label("Attach files to this Task")
            .tooltip(|window, cx| Tooltip::new("Attach files to this Task").build(window, cx))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(ATTACH_SIDE))
            .child(Icon::new(IconName::Paperclip).size(px(ATTACH_ICON_SIZE)))
            .on_click(move |_, _, cx| {
                board.update(cx, |board, cx| board.pick_attachments(&task_id, cx));
            });
        Some(button)
    }

    /// How to post, or the files being attached to the Task: their tiles may be scrolled out of
    /// sight of the composer they were pasted in.
    fn hint(&self, cx: &App) -> SharedString {
        let board = self.board.read(cx);
        let attaching = board
            .selected_task_id()
            .filter(|_| self.writing == Writing::Comment)
            .map_or(0, |task_id| board.pending_attachments().of(task_id).count());
        match attaching {
            0 => self.writing.hint().into(),
            1 => "Attaching 1 file\u{2026}".into(),
            count => format!("Attaching {count} files\u{2026}").into(),
        }
    }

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

/// The button that attaches files, if any, the hint, then the button that posts.
fn footer(attach: Option<HoverSurface>, hint: SharedString, send: HoverSurface) -> gpui_kit::Div {
    let hint = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(hint);
    h_flex()
        .items_center()
        .gap(px(8.))
        .children(attach)
        .child(hint)
        .child(send)
}
