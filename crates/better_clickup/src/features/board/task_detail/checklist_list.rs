//! The Checklists of a Task, as the Spatial sheet lists them: each under its name with how many
//! of its items are ticked off, then one row per item, a box ticked once the item is, and its
//! name, faded and struck through once ticked. A nested item sits indented under its parent.

use clickup::{Checklist, ChecklistItem};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, div, px, rgb,
};

use crate::components::ProgressBar;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const CHECKLIST_GAP: f32 = 18.;
const HEADER_GAP: f32 = 10.;
const BAR_WIDTH: f32 = 64.;
const ROW_HEIGHT: f32 = 32.;
const ROW_GAP: f32 = 2.;
/// How far each level of nesting pushes an item right.
const INDENT: f32 = 22.;
/// The box, as large as the checkbox of the design.
const BOX_SIDE: f32 = 16.;
const BOX_RADIUS: f32 = 4.;
const BOX_EDGE: f32 = 1.5;
const TICK_SIZE: f32 = 11.;
/// The name of a Checklist ClickUp sends without one.
const UNNAMED: &str = "Checklist";

/// The Checklists of a Task, one after the other.
#[derive(IntoElement)]
pub struct ChecklistList {
    checklists: Vec<ChecklistBlock>,
}

impl ChecklistList {
    /// The Checklists of `checklists`; none for a Task without any.
    pub fn of(checklists: &[Checklist]) -> Option<Self> {
        (!checklists.is_empty()).then(|| Self {
            checklists: checklists.iter().map(ChecklistBlock::new).collect(),
        })
    }
}

impl RenderOnce for ChecklistList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        v_flex()
            .gap(px(CHECKLIST_GAP))
            .children(self.checklists.into_iter().map(ChecklistBlock::block))
    }
}

/// What a Checklist shows: its name, how far it is, and its items.
struct ChecklistBlock {
    name: SharedString,
    resolved: usize,
    total: usize,
    rows: Vec<ItemRow>,
}

impl ChecklistBlock {
    fn new(checklist: &Checklist) -> Self {
        let name = if checklist.name.trim().is_empty() {
            SharedString::new_static(UNNAMED)
        } else {
            SharedString::from(checklist.name.clone())
        };
        Self {
            name,
            resolved: checklist.resolved_count(),
            total: checklist.items.len(),
            rows: checklist.items.iter().map(ItemRow::new).collect(),
        }
    }

    /// The header, then the rows.
    fn block(self) -> Div {
        let rows = v_flex()
            .gap(px(ROW_GAP))
            .children(self.rows.into_iter().map(ItemRow::row));
        v_flex()
            .gap(px(HEADER_GAP))
            .child(header(self.name, self.resolved, self.total))
            .child(rows)
    }
}

/// The name of a Checklist, and how many of its items are ticked off as a bar and in numbers.
fn header(name: SharedString, resolved: usize, total: usize) -> Div {
    let title = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(colors().muted))
        .child(name);
    let count = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(SMALL_TEXT_SIZE))
        .child(format!("{resolved} of {total}"));
    h_flex()
        .items_center()
        .gap(px(10.))
        .child(title)
        .when(total > 0, |header| {
            header.child(ProgressBar::new(resolved, total).w(px(BAR_WIDTH)))
        })
        .child(count)
}

/// What a row shows of an item.
struct ItemRow {
    name: SharedString,
    resolved: bool,
    depth: usize,
}

impl ItemRow {
    fn new(item: &ChecklistItem) -> Self {
        Self {
            name: SharedString::from(item.name.clone()),
            resolved: item.resolved,
            depth: item.depth,
        }
    }

    /// The box, then the name, indented by the depth of the item.
    fn row(self) -> Div {
        let name = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_color(rgb(if self.resolved {
                colors().muted
            } else {
                colors().text_strong
            }))
            .when(self.resolved, Div::line_through)
            .child(self.name);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a Checklist nests a handful of levels at most"
        )]
        let indent = INDENT * self.depth as f32;
        h_flex()
            .items_center()
            .gap(px(10.))
            .min_h(px(ROW_HEIGHT))
            .pl(px(8. + indent))
            .pr(px(8.))
            .child(check_box(self.resolved))
            .child(name)
    }
}

/// The box of an item: empty, or filled in ink under a white tick once `resolved`.
fn check_box(resolved: bool) -> Div {
    let check_box = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(BOX_SIDE))
        .rounded(px(BOX_RADIUS));
    if resolved {
        return check_box.bg(rgb(colors().ink)).child(
            Icon::new(IconName::Check)
                .size(px(TICK_SIZE))
                .text_color(rgb(colors().surface)),
        );
    }
    check_box
        .bg(rgb(colors().surface))
        .border(px(BOX_EDGE))
        .border_color(rgb(colors().border_strong))
}
