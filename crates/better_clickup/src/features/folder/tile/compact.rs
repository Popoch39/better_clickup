//! The tile of a List past the first: how many Tasks are open, each group of Statuses as a bar
//! over a dot per Task, and a line on what needs attention, with who works in it.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{Div, FontWeight, Hsla, ParentElement as _, Styled as _, div, px, relative, rgb};

use super::parts::{group_color, list_mark, phase_chip, revealed};
use crate::components::AvatarStack;
use crate::features::folder::digest::{GroupDigest, ListDigest, ListPhase, StatusGroup};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const MARK_SIDE: f32 = 26.;
const NAME_SIZE: f32 = 16.;
const OPEN_COUNT_SIZE: f32 = 22.;
const DOT_SIDE: f32 = 7.;
const DOT_GAP: f32 = 3.;
/// Three rows of dots: a group with more Tasks shows as many as fit.
const DOTS_HEIGHT: f32 = DOT_SIDE * 3. + DOT_GAP * 2.;
const MAX_DOTS: usize = 30;
const COUNT_SIZE: f32 = 11.;
const AVATAR_SIDE: f32 = 20.;
const PEOPLE_SHOWN: usize = 3;
const ARROW_SIDE: f32 = 26.;
const ARROW_SIZE: f32 = 14.;

/// The tile of the List `name`, the way into its Board view and the counts of its groups shown
/// as far as `reveal`.
pub fn compact(name: &str, digest: &ListDigest, reveal: f32) -> Div {
    v_flex()
        .size_full()
        .gap(px(12.))
        .child(heading(name, digest, reveal))
        .child(open_count(digest))
        .child(groups(digest, reveal))
        .child(footer(digest))
}

fn heading(name: &str, digest: &ListDigest, reveal: f32) -> Div {
    let name = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(NAME_SIZE))
        .line_height(relative(1.2))
        .text_color(rgb(colors().ink))
        .child(name.to_owned());
    h_flex()
        .items_center()
        .gap(px(8.))
        .child(list_mark(MARK_SIDE, Some(digest)))
        .child(name)
        .child(phase_chip(digest.phase()))
        .child(revealed(arrow(), reveal))
}

/// The ink square that says the tile leads somewhere.
fn arrow() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(ARROW_SIDE))
        .rounded(px(8.))
        .bg(rgb(colors().ink))
        .text_color(rgb(colors().surface))
        .child(Icon::new(IconName::ArrowRight).size(px(ARROW_SIZE)))
}

fn open_count(digest: &ListDigest) -> Div {
    h_flex()
        .items_baseline()
        .gap(px(6.))
        .child(
            div()
                .display_font()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(OPEN_COUNT_SIZE))
                .line_height(relative(1.))
                .text_color(rgb(colors().ink))
                .child(digest.open().to_string()),
        )
        .child(
            div()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(colors().muted))
                .child(format!("open, {} done", digest.done())),
        )
}

fn groups(digest: &ListDigest, reveal: f32) -> Div {
    h_flex()
        .flex_1()
        .min_h_0()
        .items_start()
        .gap(px(10.))
        .children(StatusGroup::ALL.map(|group| group_dots(group, digest.group(group), reveal)))
}

/// A group of Statuses: its bar, a dot per Task, the overdue ones first, and its count, which
/// the pointer reveals.
fn group_dots(group: StatusGroup, tasks: &GroupDigest, reveal: f32) -> Div {
    let color = group_color(group);
    let shown = tasks.count.min(MAX_DOTS);
    let dots = (0..shown).map(|place| {
        let fill = if place < tasks.overdue {
            colors().group_overdue
        } else {
            color
        };
        div()
            .flex_none()
            .size(px(DOT_SIDE))
            .rounded(px(2.))
            .bg(rgb(fill))
    });
    let count = h_flex()
        .gap(px(3.))
        .text_size(px(COUNT_SIZE))
        .opacity(reveal)
        .child(
            div()
                .display_font()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colors().text_secondary))
                .child(tasks.count.to_string()),
        )
        .child(
            div()
                .truncate()
                .text_color(rgb(colors().muted))
                .child(group.label()),
        );
    v_flex()
        .flex_1()
        .min_w_0()
        .gap(px(7.))
        .child(div().h(px(3.)).rounded(px(2.)).bg(rgb(color)))
        .child(
            h_flex()
                .flex_wrap()
                .content_start()
                .gap(px(DOT_GAP))
                .h(px(DOTS_HEIGHT))
                .overflow_hidden()
                .children(dots),
        )
        .child(count)
}

/// What needs attention in the List, and who works in it.
fn footer(digest: &ListDigest) -> Div {
    let (note, color, weight) = foot_note(digest);
    let people = (!digest.assignees.is_empty())
        .then(|| AvatarStack::new(&digest.assignees, px(AVATAR_SIDE)).limit(PEOPLE_SHOWN));
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .pt(px(10.))
        .border_t_1()
        .border_color(rgb(colors().border_soft))
        .text_size(px(SMALL_TEXT_SIZE))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(color)
                .font_weight(weight)
                .child(note),
        )
        .children(people)
}

/// The line under the dots: the overdue Tasks first, then those assigned to nobody, then how
/// far the List is.
fn foot_note(digest: &ListDigest) -> (String, Hsla, FontWeight) {
    let muted = |note: String| (note, rgb(colors().muted).into(), FontWeight::NORMAL);
    let overdue = digest.overdue();
    if overdue > 0 {
        let note = match &digest.oldest_overdue {
            Some(oldest) => format!("{overdue} overdue, oldest {oldest}"),
            None => format!("{overdue} overdue"),
        };
        return (note, rgb(colors().danger).into(), FontWeight::MEDIUM);
    }
    if digest.unassigned > 0 {
        return muted(format!("{} assigned to nobody", digest.unassigned));
    }
    match digest.phase() {
        ListPhase::Empty => muted("No Tasks yet".to_owned()),
        ListPhase::Done => muted("Every Task is done".to_owned()),
        ListPhase::NotStarted | ListPhase::InProgress => {
            let in_progress = digest.group(StatusGroup::InProgress).count;
            muted(format!("{in_progress} in progress"))
        }
    }
}
