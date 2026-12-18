//! What the panel of the status menu shows, top to bottom: the search field, then the Statuses
//! the query keeps, each group under its title. The highlighted row is tinted, the tint easing
//! from one row to the next as the arrows or the pointer move it; the Status of the Task wears a
//! check. Past its height the list scrolls, and follows the highlight as the arrows move it.

use clickup::{Status, StatusKind};
use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, Context, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};

use super::choices::Group;
use super::panel::StatusPanel;
use crate::components::{KeyCap, TextField, section_title, status_ring};
use crate::format::status_label;
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::{HIGHLIGHT, ease_control, eased};
use crate::theme::palette::{colors, status_color};

pub const PANEL_WIDTH: f32 = 248.;
const PADDING: f32 = 6.;
const SEARCH_HEIGHT: f32 = 40.;
const TITLE_HEIGHT: f32 = 28.;
const ROW_HEIGHT: f32 = 34.;
/// The line that tells that no Status matches.
const NOTE_HEIGHT: f32 = 36.;
/// Past this height the list scrolls.
const MAX_LIST_HEIGHT: f32 = 340.;
/// The edge of the panel, above and below.
const EDGES: f32 = 2.;
const CHECK_SIZE: f32 = 14.;
/// The box the Enter hint of a row is centred in.
const HINT_BOX: f32 = 22.;

/// What the rows show, read once per render.
pub(super) struct RowsState<'a> {
    pub shown: &'a [Status],
    pub highlighted: usize,
    /// The name of the Status the Task is at.
    pub current: Option<&'a str>,
}

/// One line of the list, as high as [`Line::height`] says, so that the panel knows its height
/// before it draws.
enum Line<'a> {
    Title(Group),
    Status { status: &'a Status, index: usize },
    NoMatch,
}

impl Line<'_> {
    fn height(&self) -> f32 {
        match self {
            Self::Title(_) => TITLE_HEIGHT,
            Self::Status { .. } => ROW_HEIGHT,
            Self::NoMatch => NOTE_HEIGHT,
        }
    }
}

/// The lines of the list: each group of Statuses under its title, or that none matches.
fn lines(shown: &[Status]) -> Vec<Line<'_>> {
    if shown.is_empty() {
        return vec![Line::NoMatch];
    }
    let mut lines = Vec::with_capacity(shown.len() + 4);
    let mut group = None;
    for (index, status) in shown.iter().enumerate() {
        let status_group = Group::of(status.kind);
        if group != Some(status_group) {
            group = Some(status_group);
            lines.push(Line::Title(status_group));
        }
        lines.push(Line::Status { status, index });
    }
    lines
}

/// How high the panel is for what it lists: the panel fills the box its layout gives it, rather
/// than set its height from its content.
pub fn panel_height(shown: &[Status]) -> f32 {
    EDGES + PADDING + SEARCH_HEIGHT + list_height(&lines(shown))
}

/// How high the list is: its lines and the space around them, up to the height past which it
/// scrolls.
fn list_height(lines: &[Line]) -> f32 {
    let content: f32 = lines.iter().map(Line::height).sum();
    (PADDING + content + PADDING).min(MAX_LIST_HEIGHT)
}

/// Scrolls the list just enough to show the Status listed at `index`. The first Status of a
/// group shows under its title.
pub(super) fn show_status(shown: &[Status], index: usize, scroll: &ScrollHandle) {
    let lines = lines(shown);
    let Some(line) = lines
        .iter()
        .position(|line| matches!(line, Line::Status { index: at, .. } if *at == index))
    else {
        return;
    };
    let first_of_group = line > 0 && matches!(lines[line - 1], Line::Title(_));
    scroll.scroll_to_item(if first_of_group { line - 1 } else { line });
}

/// The field the query is typed in.
pub(super) fn search_row(query: &Entity<InputState>) -> Div {
    div()
        .flex_none()
        .px(px(PADDING))
        .pt(px(PADDING))
        .child(TextField::new("status-menu-search", query))
}

/// The lines of the list, the Status at `state.highlighted` tinted.
pub(super) fn status_list(
    state: &RowsState,
    scroll: &ScrollHandle,
    window: &mut Window,
    cx: &mut Context<StatusPanel>,
) -> Stateful<Div> {
    let lines = lines(state.shown);
    let height = list_height(&lines);
    let mut list = div()
        .id("status-menu-statuses")
        .flex_none()
        .h(px(height))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .p(px(PADDING));
    for line in lines {
        list = list.child(match line {
            Line::Title(group) => group_title(group.title()).into_any_element(),
            Line::Status { status, index } => StatusRow {
                status,
                index,
                highlighted: index == state.highlighted,
                current: Some(status.name.as_str()) == state.current,
            }
            .render(window, cx),
            Line::NoMatch => no_match().into_any_element(),
        });
    }
    list
}

/// The title over a group of Statuses.
fn group_title(title: &'static str) -> Div {
    section_title(title)
        .flex_none()
        .flex()
        .items_end()
        .h(px(TITLE_HEIGHT))
        .px(px(10.))
        .pb(px(6.))
}

/// That no Status has the name typed.
fn no_match() -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(NOTE_HEIGHT))
        .px(px(10.))
        .text_color(rgb(colors().muted))
        .child("No matching status")
}

/// The row of a Status: its mark, its name, the check of the Status of the Task, and the Enter
/// hint while it is highlighted. The pointer moving over it highlights it, and a click moves the
/// Task to it.
struct StatusRow<'a> {
    status: &'a Status,
    /// Where the Status is listed.
    index: usize,
    highlighted: bool,
    current: bool,
}

impl StatusRow<'_> {
    fn render(self, window: &mut Window, cx: &mut Context<StatusPanel>) -> AnyElement {
        // Keyed by Status: the tint follows the row as the query moves it.
        let id = ElementId::Name(SharedString::from(format!(
            "status-choice-{}",
            self.status.name
        )));
        let tint: Hsla = rgb(colors().hover).into();
        // Transparent as the tint itself, so that only its opacity eases.
        let fill_target = if self.highlighted {
            tint
        } else {
            tint.opacity(0.)
        };
        let fill = transition(
            (id.clone(), "fill"),
            fill_target,
            eased(HIGHLIGHT),
            window,
            cx,
        );
        let hint = transition(
            (id.clone(), "hint"),
            if self.highlighted { 1. } else { 0. },
            eased(HIGHLIGHT),
            window,
            cx,
        );
        let check = ease_control(
            (id.clone(), "check"),
            if self.current { 1. } else { 0. },
            window,
            cx,
        );
        let index = self.index;
        let weight = if self.current {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        };
        h_flex()
            .id(id)
            .flex_none()
            .h(px(ROW_HEIGHT))
            .gap(px(10.))
            .px(px(10.))
            .rounded(px(RADIUS_ROW))
            .bg(fill)
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |panel, _, _, cx| panel.highlight(index, cx)))
            .on_click(cx.listener(move |panel, _, _, cx| panel.pick_at(index, cx)))
            .child(status_mark(self.status))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(weight)
                    .child(SharedString::from(status_label(&self.status.name))),
            )
            .child(check_mark(check))
            .child(enter_hint(hint))
            .into_any_element()
    }
}

/// The mark of `status`, as the check of a row draws it.
fn status_mark(status: &Status) -> Div {
    let done = if status.is_done() { 1. } else { 0. };
    status_ring(
        status_color(status.color.as_deref()),
        done,
        status.kind == StatusKind::Custom,
    )
}

/// The check of the Status of the Task, as visible as `shown` from 0 to 1.
fn check_mark(shown: f32) -> Div {
    div().flex_none().opacity(shown).child(
        Icon::new(IconName::Check)
            .size(px(CHECK_SIZE))
            .text_color(rgb(colors().accent)),
    )
}

/// The key that moves the Task to the highlighted Status, as visible as `shown` from 0 to 1.
fn enter_hint(shown: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .justify_center()
        .w(px(HINT_BOX))
        .opacity(shown)
        .child(KeyCap::new("\u{21b5}").outlined())
}
