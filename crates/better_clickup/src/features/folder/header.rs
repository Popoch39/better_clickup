//! The header of the Folder page: where the Folder sits, its name, who works in it, and across
//! its Lists how many Tasks are overdue, assigned to nobody and done.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    App, Div, FontWeight, Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, relative, rgb,
};

use super::folder_summary::FolderSummary;
use crate::components::{AvatarStack, Skeleton};
use crate::session::SelectedFolder;
use crate::theme::metrics::{RADIUS_CARD, RADIUS_CONTROL, RADIUS_PANEL};
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const MARK_SIDE: f32 = 44.;
const MARK_ICON_SIZE: f32 = 20.;
const TITLE_SIZE: f32 = 28.;
const TITLE_LINE_HEIGHT: f32 = 1.15;
const PATH_CHEVRON_SIZE: f32 = 12.;
/// The name block keeps this width before the people wrap under it.
const NAME_MIN_WIDTH: f32 = 200.;
const AVATAR_SIDE: f32 = 30.;
const MEMBERS_SHOWN: usize = 5;
const STAT_NUMBER_SIZE: f32 = 24.;
const STAT_DIVIDER_HEIGHT: f32 = 28.;
/// The widths of the notes of the stats while the boards load, varied so they read as words.
const SKELETON_NOTE_WIDTHS: [f32; 3] = [132., 108., 96.];

#[derive(IntoElement)]
pub struct FolderHeader {
    space_name: SharedString,
    name: SharedString,
    /// What the header says across the Lists, once every board has loaded or failed.
    summary: Option<Rc<FolderSummary>>,
}

impl FolderHeader {
    pub fn new(selected: &SelectedFolder, summary: Option<Rc<FolderSummary>>) -> Self {
        Self {
            space_name: selected.space_name.clone().into(),
            name: selected.folder.name.clone().into(),
            summary,
        }
    }

    /// The Folder mark, its path and its name, and who works in it.
    fn identity(&self) -> Div {
        let name = v_flex()
            .flex_1()
            .min_w(px(NAME_MIN_WIDTH))
            .child(path(self.space_name.clone()))
            .child(title(self.name.clone()));
        let members = self
            .summary
            .as_deref()
            .filter(|summary| !summary.members.is_empty())
            .map(|summary| {
                let stack =
                    AvatarStack::new(&summary.members, px(AVATAR_SIDE)).limit(MEMBERS_SHOWN);
                fade_in(div().flex_none().child(stack), "folder-members")
            });
        h_flex()
            .flex_wrap()
            .items_center()
            .gap(px(20.))
            .child(folder_mark())
            .child(name)
            .children(members)
    }
}

impl RenderOnce for FolderHeader {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let stats = match self.summary.as_deref() {
            Some(summary) => fade_in(stats(summary), "folder-stats").into_any_element(),
            None => skeleton_stats().into_any_element(),
        };
        v_flex()
            .flex_none()
            .gap(px(12.))
            .pt(px(16.))
            .pb(px(10.))
            .px(px(20.))
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(rgb(colors().border))
            .rounded(px(RADIUS_PANEL))
            .child(self.identity())
            .child(stats_row().child(stats))
    }
}

fn folder_mark() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(MARK_SIDE))
        .rounded(px(RADIUS_CARD))
        .bg(rgb(colors().background))
        .text_color(rgb(colors().ink))
        .child(Icon::new(IconName::Folder).size(px(MARK_ICON_SIZE)))
}

/// The Space of the Folder, then what it is.
fn path(space_name: SharedString) -> Div {
    h_flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(space_name)
        .child(Icon::new(IconName::ChevronRight).size(px(PATH_CHEVRON_SIZE)))
        .child("Folder")
}

fn title(name: SharedString) -> Div {
    div()
        .mt(px(2.))
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .line_height(relative(TITLE_LINE_HEIGHT))
        .text_color(rgb(colors().ink))
        .truncate()
        .child(name)
}

/// The row of the stats, under a hairline, its stats reaching a little past the name above so
/// that their text lines up with it.
fn stats_row() -> Div {
    div()
        .border_t_1()
        .border_color(rgb(colors().border_soft))
        .pt(px(10.))
        .mx(px(-8.))
}

fn stats(summary: &FolderSummary) -> Div {
    let overdue_color: Hsla = if summary.overdue > 0 {
        rgb(colors().danger).into()
    } else {
        rgb(colors().ink).into()
    };
    stat_list([
        stat(
            summary.overdue,
            overdue_color,
            "Overdue",
            &summary.overdue_note,
        ),
        stat(
            summary.unassigned,
            rgb(colors().ink).into(),
            "Unassigned",
            &summary.unassigned_note,
        ),
        stat(
            summary.done,
            rgb(colors().ink).into(),
            "Done",
            &summary.done_note,
        ),
    ])
}

/// The stats side by side, a thin rule between each.
fn stat_list(stats: [Div; 3]) -> Div {
    let mut row = h_flex().flex_wrap().items_center().gap(px(6.));
    for (place, stat) in stats.into_iter().enumerate() {
        if place > 0 {
            row = row.child(stat_divider());
        }
        row = row.child(stat);
    }
    row
}

/// A count in large figures, with what it counts and a note under it.
fn stat(count: usize, color: Hsla, label: &'static str, note: &str) -> Div {
    let number = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(STAT_NUMBER_SIZE))
        .line_height(relative(1.))
        .text_color(color)
        .child(count.to_string());
    let words = v_flex()
        .gap(px(2.))
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(colors().ink))
                .child(label),
        )
        .child(
            div()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(colors().muted))
                .child(note.to_owned()),
        );
    stat_frame().child(number).child(words)
}

fn stat_frame() -> Div {
    h_flex()
        .items_center()
        .gap(px(10.))
        .py(px(6.))
        .pl(px(8.))
        .pr(px(12.))
        .rounded(px(RADIUS_CONTROL))
}

fn stat_divider() -> Div {
    div()
        .flex_none()
        .w(px(1.))
        .h(px(STAT_DIVIDER_HEIGHT))
        .bg(rgb(colors().border))
}

/// The stats while the boards load: a square for each count, two bars for its words.
fn skeleton_stats() -> Div {
    stat_list(SKELETON_NOTE_WIDTHS.map(|width| {
        stat_frame()
            .child(Skeleton::new().size(px(STAT_NUMBER_SIZE)))
            .child(
                v_flex()
                    .gap(px(6.))
                    .child(Skeleton::new().w(px(width * 0.6)).h(px(10.)))
                    .child(Skeleton::new().w(px(width)).h(px(9.))),
            )
    }))
}
