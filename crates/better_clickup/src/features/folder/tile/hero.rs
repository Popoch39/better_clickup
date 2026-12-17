//! The hero tile: the first List of the Folder, with its first Tasks by name in a small board of
//! its groups of Statuses, and how far it is along a bar.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{Div, FontWeight, ParentElement as _, Styled as _, div, px, relative, rgb};

use super::parts::{assignee_mark, group_color, group_dot_color, list_mark, phase_chip, revealed};
use crate::features::folder::digest::{GroupDigest, ListDigest, StatusGroup, TaskPreview};
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const MARK_SIDE: f32 = 30.;
const NAME_SIZE: f32 = 20.;
const PROGRESS_SIZE: f32 = 15.;
const BAR_HEIGHT: f32 = 8.;
const CARD_TEXT_SIZE: f32 = 12.;
const CARD_META_SIZE: f32 = 11.;
const CARD_AVATAR_SIDE: f32 = 16.;
const GROUP_DOT_SIDE: f32 = 7.;
const ICON_SIZE: f32 = 14.;

/// The hero tile of the List `name`, the way into its Board view shown as far as `reveal`.
pub fn hero(name: &str, digest: &ListDigest, reveal: f32) -> Div {
    v_flex()
        .size_full()
        .gap(px(14.))
        .child(heading(name, digest, reveal))
        .child(mini_board(digest))
        .child(progress(digest))
}

fn heading(name: &str, digest: &ListDigest, reveal: f32) -> Div {
    let name = div()
        .min_w_0()
        .truncate()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(NAME_SIZE))
        .line_height(relative(1.2))
        .text_color(rgb(colors().ink))
        .child(name.to_owned());
    let counts = div()
        .flex_none()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(format!("{} open, {} done", digest.open(), digest.done()));
    h_flex()
        .items_center()
        .gap(px(10.))
        .child(list_mark(MARK_SIDE, Some(digest)))
        .child(name)
        .child(phase_chip(digest.phase()))
        .child(div().flex_1())
        .child(counts)
        .child(revealed(open_board_hint(), reveal))
}

/// The ink pill that says where the tile leads.
fn open_board_hint() -> Div {
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .h(px(28.))
        .px(px(10.))
        .rounded(px(8.))
        .bg(rgb(colors().ink))
        .text_color(rgb(colors().surface))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .child("Open Board view")
        .child(Icon::new(IconName::ArrowRight).size(px(ICON_SIZE)))
}

/// One column per group of Statuses, with its first Tasks.
fn mini_board(digest: &ListDigest) -> Div {
    h_flex()
        .flex_1()
        .min_h_0()
        .items_start()
        .gap(px(8.))
        .children(StatusGroup::ALL.map(|group| mini_column(group, digest.group(group))))
}

fn mini_column(group: StatusGroup, tasks: &GroupDigest) -> Div {
    let done = group == StatusGroup::Done;
    v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .gap(px(6.))
        .p(px(8.))
        .rounded(px(RADIUS_CONTROL))
        .bg(rgb(colors().background))
        .child(column_heading(group, tasks.count))
        .children(tasks.previews.iter().map(|task| preview_card(task, done)))
}

fn column_heading(group: StatusGroup, count: usize) -> Div {
    let count = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(CARD_META_SIZE))
        .px(px(7.))
        .rounded_full()
        .bg(rgb(colors().surface))
        .child(count.to_string());
    h_flex()
        .items_center()
        .gap(px(6.))
        .px(px(2.))
        .text_size(px(CARD_TEXT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(colors().ink))
        .child(
            div()
                .flex_none()
                .size(px(GROUP_DOT_SIDE))
                .rounded_full()
                .bg(rgb(group_dot_color(group))),
        )
        .child(div().flex_1().min_w_0().truncate().child(group.label()))
        .child(count)
}

/// A Task by name, its id, its overdue date and who it is assigned to; reddened while overdue,
/// softened once done.
fn preview_card(task: &TaskPreview, done: bool) -> Div {
    let overdue = task.overdue.is_some();
    let (fill, edge) = if overdue {
        (colors().overdue_card, colors().overdue_card_border)
    } else {
        (colors().surface, colors().border)
    };
    let name = div()
        .truncate()
        .text_size(px(CARD_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .line_height(px(16.))
        .text_color(rgb(if done { colors().muted } else { colors().ink }))
        .child(task.name.clone());
    v_flex()
        .flex_none()
        .min_w_0()
        .gap(px(4.))
        .px(px(8.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(rgb(fill))
        .border_1()
        .border_color(rgb(edge))
        .child(name)
        .child(card_meta(task))
}

fn card_meta(task: &TaskPreview) -> Div {
    let custom_id = task.custom_id.clone().map(|id| {
        div()
            .display_font()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(colors().muted))
            .child(id)
    });
    let overdue = task.overdue.clone().map(|label| {
        div()
            .min_w_0()
            .truncate()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(colors().danger))
            .child(label)
    });
    h_flex()
        .items_center()
        .gap(px(6.))
        .h(px(16.))
        .text_size(px(CARD_META_SIZE))
        .children(custom_id)
        .children(overdue)
        .child(div().flex_1())
        .child(assignee_mark(task.assignee.as_ref(), CARD_AVATAR_SIDE))
}

/// How many Tasks are done, the bar of the groups, and whether any is overdue.
fn progress(digest: &ListDigest) -> Div {
    let done = v_flex()
        .flex_none()
        .gap(px(2.))
        .child(
            div()
                .display_font()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(PROGRESS_SIZE))
                .line_height(relative(1.2))
                .text_color(rgb(colors().ink))
                .child(format!("{} of {} done", digest.done(), digest.total())),
        )
        .child(
            div()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(colors().muted))
                .child(format!("{} open", digest.open())),
        );
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(16.))
        .child(done)
        .child(group_bar(digest))
        .child(pace(digest.overdue()))
}

/// A bar split between the groups as their Tasks are, done first.
fn group_bar(digest: &ListDigest) -> Div {
    let segments = [
        StatusGroup::Done,
        StatusGroup::InProgress,
        StatusGroup::ToDo,
    ]
    .into_iter()
    .map(|group| (group_color(group), digest.group(group).count))
    .filter(|(_, count)| *count > 0)
    .map(|(color, count)| {
        div()
            .flex_grow(count as f32)
            .flex_basis(px(0.))
            .h_full()
            .rounded(px(3.))
            .bg(rgb(color))
    });
    h_flex()
        .flex_1()
        .h(px(BAR_HEIGHT))
        .gap(px(2.))
        .rounded(px(3.))
        .bg(rgb(colors().border_soft))
        .children(segments)
}

/// Whether a Task of the List is overdue: how many, in red, or a green check.
fn pace(overdue: usize) -> Div {
    let (icon, color, label) = if overdue > 0 {
        (
            IconName::TriangleAlert,
            colors().danger,
            format!("{overdue} overdue"),
        )
    } else {
        (
            IconName::Check,
            colors().success_text,
            "Nothing overdue".to_owned(),
        )
    };
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(color))
        .child(Icon::new(icon).size(px(ICON_SIZE)))
        .child(label)
}
