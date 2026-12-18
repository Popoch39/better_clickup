//! One Comment of a Task: who wrote it and when, what they wrote, and how many replies it has.
//! A Comment the user just posted rises in, faded while ClickUp takes it; one of theirs offers a
//! menu to delete it, folds away while its deletion waits, and unfolds back when it is undone.

use std::time::SystemTime;

use clickup::Comment;
use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, Div, ElementId, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, SharedString, Stateful, Styled as _, Window, div,
    px, relative, rgb,
};

use super::comment_images::CommentImages;
use crate::components::{Avatar, Collapse, HoverSurface, PointerState};
use crate::features::board::state::Board;
use crate::format::{relative_time, replies_label};
use crate::theme::motion::{self, LEAVE, ease_control, rise_in};
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const AVATAR_SIDE: f32 = 28.;
const LINE_HEIGHT: f32 = 1.5;
/// The bubble that holds what the Comment says: rounded but for the corner by its author.
const BUBBLE_RADIUS: f32 = 12.;
const BUBBLE_TAIL_RADIUS: f32 = 4.;
const BUBBLE_PADDING_X: f32 = 12.;
const BUBBLE_PADDING_Y: f32 = 10.;
/// How faded a Comment is while ClickUp takes it.
const SENDING_OPACITY: f32 = 0.55;
const MORE_SIDE: f32 = 26.;
const MORE_ICON_SIZE: f32 = 16.;

#[derive(IntoElement)]
pub(super) struct CommentRow {
    board: Entity<Board>,
    comment_id: String,
    /// Whether the Authorized User wrote it, and so may delete it.
    own: bool,
    /// The space under the Comment, which folds away with it.
    gap: f32,
    avatar: Avatar,
    author: SharedString,
    /// "· 35m ago", unless the date of the Comment did not read.
    age: Option<SharedString>,
    /// What the Comment says, unless it holds only images.
    text: Option<SharedString>,
    images: Option<CommentImages>,
    replies: Option<SharedString>,
}

impl CommentRow {
    /// `comment`, of the selected Task of `board`, with `gap` under it.
    pub(super) fn new(comment: &Comment, board: &Entity<Board>, own: bool, gap: f32) -> Self {
        let age = comment.date.map(|date| {
            let elapsed = SystemTime::now().duration_since(date).unwrap_or_default();
            format!("· {}", relative_time(elapsed)).into()
        });
        Self {
            board: board.clone(),
            comment_id: comment.id.clone(),
            own,
            gap,
            avatar: Avatar::for_user(&comment.author, px(AVATAR_SIDE)),
            author: comment.author.username.clone().into(),
            age,
            text: (!comment.text.is_empty()).then(|| comment.text.clone().into()),
            images: CommentImages::of(&comment.id, &comment.images, board),
            replies: replies_label(comment.reply_count).map(Into::into),
        }
    }

    /// Who wrote the Comment, and when; that it is sending while ClickUp takes it.
    fn byline(&mut self, sending: bool) -> gpui_kit::Div {
        let age = if sending {
            Some("· Sending\u{2026}".into())
        } else {
            self.age.take()
        };
        h_flex()
            .gap(px(4.))
            .text_size(px(SMALL_TEXT_SIZE))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.author.clone()),
            )
            .when_some(age, |byline, age: SharedString| {
                byline.child(div().flex_none().text_color(rgb(colors().muted)).child(age))
            })
    }
}

impl RenderOnce for CommentRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (sending, deleting) = self.progress(cx);
        let id = row_id(&self.comment_id);
        let pointer = PointerState::track(&id, window, cx);
        let deletable = self.own && !sending && !deleting;
        let hovered = deletable && pointer.hovered(cx);
        let actions = ease_control((id.clone(), "actions"), on_off(hovered), window, cx);
        let fold = motion::eased(LEAVE);
        let folded = transition((id.clone(), "folded"), on_off(deleting), fold, window, cx);
        let (board, comment_id) = (self.board.clone(), self.comment_id.clone());
        let row = self.row(pointer.attach(h_flex().id(id.clone())), sending, window, cx);
        let row = if deletable {
            with_actions(row, &id, &board, &comment_id, actions)
        } else {
            row.into_any_element()
        };
        fold_or_arrive(div().child(row), &comment_id, sending, folded)
    }
}

impl CommentRow {
    /// Whether ClickUp is taking the Comment, and whether its deletion waits.
    fn progress(&self, cx: &App) -> (bool, bool) {
        let board = self.board.read(cx);
        (
            board.comment_is_sending(&self.comment_id),
            board.comment_is_deleting(&self.comment_id),
        )
    }

    /// The avatar of the author beside the Comment, laid out on `row`, faded while ClickUp takes
    /// it.
    fn row(
        mut self,
        row: Stateful<Div>,
        sending: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let faded = if sending { SENDING_OPACITY } else { 1. };
        let opacity = ease_control((row_id(&self.comment_id), "sent"), faded, window, cx);
        let selector = format!("comment-{}", self.comment_id);
        let content = self.content(sending);
        row.debug_selector(move || selector)
            .items_start()
            .gap(px(10.))
            .pb(px(self.gap))
            .line_height(relative(LINE_HEIGHT))
            .opacity(opacity)
            .child(self.avatar)
            .child(content)
    }

    /// The byline, then what the Comment says, its images and how many replies it has.
    fn content(&mut self, sending: bool) -> Div {
        v_flex()
            .flex_1()
            .min_w_0()
            .child(self.byline(sending))
            .children(self.text.take().map(bubble))
            .children(self.images.take())
            .children(self.replies.take().map(replies))
    }
}

/// Names the row of the Comment `comment_id`, and keys what it eases.
fn row_id(comment_id: &str) -> ElementId {
    ElementId::Name(format!("comment-{comment_id}").into())
}

/// 1 when `on`, 0 otherwise, for an eased value.
fn on_off(on: bool) -> f32 {
    if on { 1. } else { 0. }
}

/// How many replies the Comment has, under it.
fn replies(replies: SharedString) -> Div {
    div()
        .mt(px(6.))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(colors().muted))
        .child(replies)
}

/// `row` with the button and the context menu that delete the Comment `comment_id`, the button
/// shown as far as `shown`.
fn with_actions(
    row: Stateful<Div>,
    row_id: &ElementId,
    board: &Entity<Board>,
    comment_id: &str,
    shown: f32,
) -> AnyElement {
    let (menu_board, menu_comment) = (board.clone(), comment_id.to_owned());
    row.child(more_button(row_id, board, comment_id, shown))
        .context_menu(move |menu, _, _| comment_menu(menu, &menu_board, &menu_comment))
        .into_any_element()
}

/// What the Comment says, in a sunken bubble under its byline, as the Spatial activity shows it.
fn bubble(text: SharedString) -> Div {
    div()
        .mt(px(4.))
        .px(px(BUBBLE_PADDING_X))
        .py(px(BUBBLE_PADDING_Y))
        .rounded(px(BUBBLE_RADIUS))
        .rounded_tl(px(BUBBLE_TAIL_RADIUS))
        .bg(rgb(colors().background))
        .child(text)
}

/// `row` folded away by `folded`, from 0 (whole) to 1 (gone), and faded as much: it folds while
/// its deletion waits, and unfolds when it is undone. Rising in while it is sending, else as it
/// is.
fn fold_or_arrive(row: Div, comment_id: &str, sending: bool, folded: f32) -> AnyElement {
    if folded > 0. {
        let id = ElementId::Name(format!("comment-folding-{comment_id}").into());
        return Collapse::new(id, row.opacity(1. - folded))
            .folded(folded)
            .into_any_element();
    }
    if sending {
        let id = ElementId::Name(format!("comment-arriving-{comment_id}").into());
        return rise_in(row, id).into_any_element();
    }
    row.into_any_element()
}

/// The button that opens the menu of a Comment of the Authorized User, as visible as `opacity`.
fn more_button(
    row_id: &ElementId,
    board: &Entity<Board>,
    comment_id: &str,
    opacity: f32,
) -> impl IntoElement {
    let (board, comment_id) = (board.clone(), comment_id.to_owned());
    HoverSurface::new(ElementId::Name(format!("{row_id}-more").into()), px(8.))
        .foreground(rgb(colors().text_secondary))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(MORE_SIDE))
        .opacity(opacity)
        .child(Icon::new(IconName::Ellipsis).size(px(MORE_ICON_SIZE)))
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
            comment_menu(menu, &board, &comment_id)
        })
}

/// What the user can do with a Comment of theirs: delete it, which an Undo toast can take back.
fn comment_menu(menu: PopupMenu, board: &Entity<Board>, comment_id: &str) -> PopupMenu {
    let (board, comment_id) = (board.clone(), comment_id.to_owned());
    menu.accessibility_label("Comment").item(
        PopupMenuItem::new("Delete comment")
            .icon(IconName::Trash)
            .danger()
            .on_click(move |_, _, cx| {
                board.update(cx, |board, cx| board.delete_comment(&comment_id, cx));
            }),
    )
}
