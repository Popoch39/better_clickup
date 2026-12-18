//! The activity of the Task the drawer or the sheet shows: what happened to it, day by day under
//! a divider that folds the day away (see `day_group.rs`), its creation and the Statuses it moved
//! to (see `event_row.rs`) among its Comments. A skeleton while the Comments load, why they could
//! not load and a way to try again. They load on their own, so the rest of the drawer or the
//! sheet never waits for them; the Status history shows once it is read.

mod day_group;
mod event_row;
mod feed;

use std::time::SystemTime;

use clickup::{Comment, StatusVisit, Task, User, UserGroup};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, FontWeight, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, div, px, relative, rgb,
};
use jiff::ZonedDateTime;

use self::day_group::DayGroup;
#[cfg(test)]
pub use self::event_row::EVENT_SELECTOR;
use self::event_row::{EventRow, StatusMark};
use self::feed::{ActivityDay, ActivityEntry, activity_days};
use super::comment_composer::CommentComposer;
use super::comment_in_view::CommentAnchor;
use super::comment_row::CommentRow;
use super::text_editor::CommentEditor;
use crate::components::{HoverSurface, Skeleton, WarningRow};
use crate::features::board::due_date::{day_label, local_date, today};
use crate::features::board::state::{Board, CommentsState};
use crate::format::{clock_label, comments_failure_message, status_label};
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::fade_in;
use crate::theme::palette::{colors, status_color};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const TITLE_SIZE: f32 = 15.;
/// The space between two things that happened.
const ENTRY_GAP: f32 = 14.;
const AVATAR_SIDE: f32 = 28.;
/// How many Comments the skeleton stands for, and the widths of their two lines.
const SKELETON_LINES: [(f32, f32); 2] = [(0.35, 0.9), (0.3, 0.6)];
const RETRY_HEIGHT: f32 = 28.;

/// The activity under a title of its own, as the drawer shows it.
#[derive(IntoElement)]
pub struct ActivitySection {
    list: AnyElement,
}

impl ActivitySection {
    /// The activity of `task`, the Task shown, whose Comments `board` loads, with
    /// `reply_composer` at the end of the thread replied in and the Authorized User's own
    /// Comments edited on `comment_editor`; `in_view` brings a Comment into view.
    pub fn new(
        task: &Task,
        board: &Entity<Board>,
        (reply_composer, comment_editor): (&Entity<CommentComposer>, &Entity<CommentEditor>),
        in_view: Option<&CommentAnchor>,
        cx: &App,
    ) -> Self {
        Self {
            list: activity_list(task, board, (reply_composer, comment_editor), in_view, cx),
        }
    }
}

impl RenderOnce for ActivitySection {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let title = div()
            .title_font()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(TITLE_SIZE))
            .child("Activity");
        v_flex().gap(px(12.)).child(title).child(self.list)
    }
}

/// The activity of `task`, the Task shown, as far as its Comments are loaded, without a title,
/// with `reply_composer` at the end of the thread replied in. The Authorized User's own Comments
/// edit on `comment_editor`, and `in_view` brings a Comment into view. Each state fades in over
/// the last.
pub fn activity_list(
    task: &Task,
    board: &Entity<Board>,
    (reply_composer, comment_editor): (&Entity<CommentComposer>, &Entity<CommentEditor>),
    in_view: Option<&CommentAnchor>,
    cx: &App,
) -> AnyElement {
    let read = board.read(cx);
    match read.comments() {
        CommentsState::Loading => fade_in(skeleton(), "comments-loading").into_any_element(),
        CommentsState::Failed(error) => fade_in(
            failure(board, comments_failure_message(error)),
            "comments-failed",
        )
        .into_any_element(),
        CommentsState::Loaded(comments) => {
            let history = read.status_history(&task.id).unwrap_or_default();
            let today = today();
            let days = activity_days(task, history, comments, today, local_date);
            if days.is_empty() {
                return fade_in(
                    div()
                        .text_color(rgb(colors().muted))
                        .child("No activity yet"),
                    "activity-none",
                )
                .into_any_element();
            }
            let rows = ActivityRows {
                task_id: &task.id,
                board,
                reply_composer,
                comment_editor,
                me: read.authorized_user(),
                my_groups: read.user_groups(),
                in_view,
            };
            let days = days.into_iter().map(|day| rows.day(day, today));
            // Each thing holds the gap under it, so that a deleted Comment folds away with its
            // gap; the last gap is taken back.
            fade_in(
                v_flex().mb(px(-ENTRY_GAP)).children(days),
                "activity-loaded",
            )
            .into_any_element()
        }
    }
}

/// What the rows of the activity of the Task `task_id` need: the board, whose Comments they
/// delete, the composer of the replies, the editor of their own Comments, and the Authorized
/// User, whose own they are and whose
/// Mentions stand out.
struct ActivityRows<'a> {
    task_id: &'a str,
    board: &'a Entity<Board>,
    reply_composer: &'a Entity<CommentComposer>,
    comment_editor: &'a Entity<CommentEditor>,
    me: &'a User,
    /// The User groups of the Authorized User, whose Mentions stand out too.
    my_groups: &'a [UserGroup],
    /// The Comment to bring into view, if any.
    in_view: Option<&'a CommentAnchor>,
}

impl ActivityRows<'_> {
    /// What happened on `day` under its divider, named as seen from `today`.
    fn day(&self, day: ActivityDay<'_>, today: jiff::civil::Date) -> DayGroup {
        let id = ElementId::Name(format!("activity-{}-{}", self.task_id, day.day).into());
        let entries = day
            .entries
            .into_iter()
            .map(|entry| self.entry(entry))
            .collect();
        DayGroup::new(id, day_label(day.day, today).into(), entries)
    }

    fn entry(&self, entry: ActivityEntry<'_>) -> AnyElement {
        match entry {
            ActivityEntry::Created { creator, at } => {
                let who = creator.map(|creator| self.name(creator));
                let id = ElementId::Name(format!("activity-created-{}", self.task_id).into());
                let row = EventRow::created(who, time_of(at), ENTRY_GAP);
                fade_in(div().child(row), id).into_any_element()
            }
            ActivityEntry::StatusChanged { from, to } => {
                let id = ElementId::Name(
                    format!("activity-status-{}-{}", self.task_id, millis(to.since)).into(),
                );
                let row =
                    EventRow::status_changed(mark(from), mark(to), time_of(to.since), ENTRY_GAP);
                // The history shows once read, after the Comments: its moves fade in.
                fade_in(div().child(row), id).into_any_element()
            }
            ActivityEntry::Comment(comment) => self.comment(comment),
        }
    }

    fn comment(&self, comment: &Comment) -> AnyElement {
        CommentRow::new(comment, self.board, (self.me, self.my_groups), ENTRY_GAP)
            .with_replies(self.reply_composer)
            .editable(self.comment_editor)
            .in_view(self.in_view)
            .into_any_element()
    }

    /// The name of `user` in a sentence of the activity: "You" for the Authorized User, as
    /// ClickUp writes it.
    fn name(&self, user: &User) -> SharedString {
        if user.id == self.me.id {
            "You".into()
        } else {
            user.username.clone().into()
        }
    }
}

/// The Status of `visit` as the sentence of a move names it.
fn mark(visit: &StatusVisit) -> StatusMark {
    StatusMark {
        name: status_label(&visit.status).into(),
        color: status_color(visit.color.as_deref()),
    }
}

/// The time of day of `instant` on the local clock, unless it cannot be placed on it.
fn time_of(instant: SystemTime) -> Option<SharedString> {
    let local = ZonedDateTime::try_from(instant).ok()?;
    Some(clock_label(local.time()).into())
}

/// `instant` in milliseconds since the Unix epoch, which tells two moves of a Task apart.
fn millis(instant: SystemTime) -> u128 {
    instant
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis())
}

/// Stands where the Comments will, laid out like them.
fn skeleton() -> Div {
    v_flex()
        .gap(px(ENTRY_GAP))
        .children(SKELETON_LINES.iter().map(|(byline, text)| {
            h_flex()
                .items_start()
                .gap(px(10.))
                .child(Skeleton::new().size(px(AVATAR_SIDE)).rounded_full())
                .child(
                    v_flex()
                        .flex_1()
                        .gap(px(8.))
                        .pt(px(2.))
                        .child(Skeleton::new().w(relative(*byline)).h(px(12.)))
                        .child(Skeleton::new().w(relative(*text)).h(px(12.))),
                )
        }))
}

/// Why the Comments could not load, in a sunken well like the description's, and a way to try
/// again.
fn failure(board: &Entity<Board>, message: SharedString) -> WarningRow {
    let board = board.clone();
    let retry = HoverSurface::new("comments-retry", px(RADIUS_ROW))
        .foreground(rgb(colors().text_secondary))
        .flex()
        .flex_none()
        .items_center()
        .h(px(RETRY_HEIGHT))
        .px(px(8.))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .on_click(move |_, _, cx| board.update(cx, |board, cx| board.reload_comments(cx)))
        .child("Try again");
    WarningRow::new(
        div()
            .text_color(rgb(colors().text_secondary))
            .child(message),
    )
    .action(retry)
    .bg(rgb(colors().well))
}
