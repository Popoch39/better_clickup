//! The results of the Command palette: one group per kind, a title over its rows. The
//! highlighted row is tinted and shows the Enter hint; both ease as the highlight moves.

use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, relative, rgb,
};

use super::search::{GroupKind, ResultGroup, SearchResult};
use super::shown_results::ShownResults;
use super::view::CommandPalette;
use crate::components::{KeyCap, WorkspaceMark, section_title};
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::motion::{self, HIGHLIGHT};
use crate::theme::palette::{BACKGROUND, MUTED, TEXT_SECONDARY, status_color};
use crate::theme::typography::SMALL_TEXT_SIZE;

/// Past this height the results scroll.
const MAX_HEIGHT: f32 = 500.;
const ROW_HEIGHT: f32 = 44.;
/// The box the mark of a row is centred in, whatever its own size.
const MARK_BOX: f32 = 24.;
/// The ring of the Status of a Task: the hole it leaves, and its stroke around it.
const STATUS_RING_HOLE: f32 = 10.;
const STATUS_RING_STROKE: f32 = 2.;
const LIST_ICON_SIZE: f32 = 16.;
/// The box the Enter hint of a row is centred in.
const HINT_BOX: f32 = 22.;
/// How much of a row the place of its result may take, before it is cut.
const LOCATION_SHARE: f32 = 0.5;

/// Where a row stands among the results, counting from the first one down across the groups.
#[derive(Clone, Copy)]
struct Place {
    index: usize,
    highlighted: bool,
    /// Whether the row answers the pointer: not while the palette leaves.
    interactive: bool,
}

pub(super) fn results_list(
    shown: &ShownResults,
    interactive: bool,
    window: &mut Window,
    cx: &mut Context<CommandPalette>,
) -> Stateful<Div> {
    let highlighted = shown.highlighted_index();
    let mut first_index = 0;
    let mut list = div()
        .id("command-palette-results")
        .max_h(px(MAX_HEIGHT))
        .overflow_y_scroll()
        .pt(px(6.))
        .px(px(8.))
        .pb(px(8.));
    for group in shown.results().groups() {
        let place = |index| Place {
            index,
            highlighted: index == highlighted,
            interactive,
        };
        list = list.child(group_section(group, first_index, place, window, cx));
        first_index += group.results.len();
    }
    list
}

/// That the query finds nothing, in place of the results.
pub(super) fn no_results(query: &str) -> Div {
    div()
        .px(px(18.))
        .py(px(28.))
        .text_center()
        .truncate()
        .text_color(rgb(MUTED))
        .child(format!("No results for \u{201c}{query}\u{201d}"))
}

/// A group: its title over its rows. `first_index` is the place of its first result.
fn group_section(
    group: &ResultGroup,
    first_index: usize,
    place: impl Fn(usize) -> Place,
    window: &mut Window,
    cx: &mut Context<CommandPalette>,
) -> Div {
    let title = section_title(group_title(group.kind))
        .px(px(10.))
        .pt(px(6.))
        .pb(px(4.));
    let mut section = v_flex().pt(px(4.)).child(title);
    for (offset, result) in group.results.iter().enumerate() {
        section = section.child(row(result, place(first_index + offset), window, cx));
    }
    section
}

/// In upper case: gpui does not transform text.
fn group_title(kind: GroupKind) -> &'static str {
    match kind {
        GroupKind::RecentTasks => "RECENT TASKS",
        GroupKind::Tasks => "TASKS",
        GroupKind::Lists => "LISTS",
        GroupKind::Workspaces => "WORKSPACES",
    }
}

/// A result: its mark, its name, where it sits, and the Enter hint while it is highlighted.
/// The pointer moving over it highlights it, and a click goes to it.
fn row(
    result: &SearchResult,
    place: Place,
    window: &mut Window,
    cx: &mut Context<CommandPalette>,
) -> Stateful<Div> {
    // Keyed by place: the row at a place keeps its tint as the results under it change.
    let id: ElementId = ("command-palette-row", place.index).into();
    let tint: Hsla = rgb(BACKGROUND).into();
    // Transparent as the tint itself, so that only its opacity eases.
    let fill_target = if place.highlighted {
        tint
    } else {
        tint.opacity(0.)
    };
    let hint_target = if place.highlighted { 1. } else { 0. };
    let eased = || motion::eased(HIGHLIGHT);
    let fill = transition((id.clone(), "fill"), fill_target, eased(), window, cx);
    let hint = transition((id.clone(), "hint"), hint_target, eased(), window, cx);
    let index = place.index;
    h_flex()
        .id(id)
        .flex_none()
        .h(px(ROW_HEIGHT))
        .gap(px(12.))
        .px(px(10.))
        .rounded(px(RADIUS_CONTROL))
        .bg(fill)
        .when(place.interactive, |row| {
            row.cursor_pointer()
                .on_mouse_move(cx.listener(move |palette, _, _, cx| palette.highlight(index, cx)))
                .on_click(cx.listener(move |palette, _, window, cx| {
                    palette.choose_at(index, window, cx);
                }))
        })
        .child(mark(result))
        .child(name(result))
        .children(result.location().map(location))
        .child(enter_hint(hint))
}

/// What tells the kind of a result at a glance, centred in a box of one width for every kind.
fn mark(result: &SearchResult) -> Div {
    let mark: AnyElement = match result {
        SearchResult::Task(task) => {
            status_ring(status_color(task.status_color.as_deref())).into_any_element()
        }
        SearchResult::List(_) => Icon::new(IconName::List)
            .size(px(LIST_ICON_SIZE))
            .text_color(rgb(TEXT_SECONDARY))
            .into_any_element(),
        SearchResult::Workspace(workspace) => WorkspaceMark::new(&workspace.name)
            .small()
            .into_any_element(),
    };
    div()
        .flex()
        .flex_none()
        .justify_center()
        .w(px(MARK_BOX))
        .child(mark)
}

/// The mark of a Task: a ring in the colour of its Status.
fn status_ring(color: Hsla) -> Div {
    div()
        .flex_none()
        .size(px(STATUS_RING_HOLE + STATUS_RING_STROKE * 2.))
        .rounded_full()
        .border(px(STATUS_RING_STROKE))
        .border_color(color)
}

/// The name of a result, cut with an ellipsis when the row is too short for it.
fn name(result: &SearchResult) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .font_weight(FontWeight::MEDIUM)
        .child(SharedString::from(result.name().to_owned()))
}

/// Where a result sits, such as "Product › Desktop app".
fn location(location: String) -> Div {
    div()
        .flex_none()
        .max_w(relative(LOCATION_SHARE))
        .truncate()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(MUTED))
        .child(location)
}

/// The key that goes to the highlighted result, as visible as `shown` from 0 to 1.
fn enter_hint(shown: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .justify_center()
        .w(px(HINT_BOX))
        .opacity(shown)
        .child(KeyCap::new("\u{21b5}").outlined())
}
