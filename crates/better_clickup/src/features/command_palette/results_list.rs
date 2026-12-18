//! The results of the Command palette: one group per kind, a title over its rows. The
//! highlighted row is tinted and shows the Enter hint; both ease as the highlight moves. Past
//! its height the list scrolls, and follows the highlight as the arrow keys move it.

use clickup::{Status, StatusKind};
use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, point, px, relative, rgb,
};

use super::search::{GroupKind, PaletteAction, Results, SearchResult};
use super::shown_results::ShownResults;
use super::view::CommandPalette;
use crate::components::{KeyCap, SpaceMarker, WorkspaceMark, section_title, status_ring};
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::motion::{self, HIGHLIGHT};
use crate::theme::palette::{colors, status_color};
use crate::theme::typography::SMALL_TEXT_SIZE;

/// Past this height the results scroll.
const MAX_HEIGHT: f32 = 500.;
const ROW_HEIGHT: f32 = 44.;
/// The space under the last row.
const END_PADDING: f32 = 8.;
/// The box the mark of a row is centred in, whatever its own size.
const MARK_BOX: f32 = 24.;
/// The side of the icon that marks a List or a Folder.
const ICON_SIZE: f32 = 16.;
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

/// The titles and the rows are all children of the list itself, so that `scroll` can bring
/// any row into view.
pub(super) fn results_list(
    shown: &ShownResults,
    interactive: bool,
    scroll: &ScrollHandle,
    window: &mut Window,
    cx: &mut Context<CommandPalette>,
) -> Stateful<Div> {
    let highlighted = shown.highlighted_index();
    let mut index = 0;
    let mut list = div()
        .id("command-palette-results")
        .max_h(px(MAX_HEIGHT))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .pt(px(6.))
        .px(px(8.));
    for group in shown.results().groups() {
        list = list.child(group_title(group.kind));
        for result in &group.results {
            let place = Place {
                index,
                highlighted: index == highlighted,
                interactive,
            };
            list = list.child(row(result, place, window, cx));
            index += 1;
        }
    }
    // The space that ends the list is a child too: the last row scrolls into view with it.
    list.child(div().h(px(END_PADDING)))
}

/// Scrolls the list just enough to show the highlighted result, as an arrow key moved the
/// highlight to it. The first result shows under the title of its group, and the last one over
/// the space that ends the list.
pub(super) fn show_highlighted(shown: &ShownResults, scroll: &ScrollHandle) {
    let (results, highlighted) = (shown.results(), shown.highlighted_index());
    if highlighted == 0 {
        show_from_the_top(scroll);
        return;
    }
    let is_last = highlighted + 1 == results.count();
    scroll.scroll_to_item(row_child(results, highlighted) + usize::from(is_last));
}

/// Shows the list from its top, as other results replace the ones it showed.
pub(super) fn show_from_the_top(scroll: &ScrollHandle) {
    // The first child is in view at the top: asking for it only withdraws a row asked for
    // before, which the list would otherwise scroll to as it draws.
    scroll.scroll_to_item(0);
    scroll.set_offset(point(px(0.), px(0.)));
}

/// The place of the row of the result at `index` among the children of the list: every group
/// up to its own puts a title before it.
fn row_child(results: &Results, index: usize) -> usize {
    let mut first_of_next_group = 0;
    let titles_before = results
        .groups()
        .iter()
        .take_while(|group| {
            let starts_before = first_of_next_group <= index;
            first_of_next_group += group.results.len();
            starts_before
        })
        .count();
    index + titles_before
}

/// That the query finds nothing, in place of the results.
pub(super) fn no_results(query: &str) -> Div {
    div()
        .px(px(18.))
        .py(px(28.))
        .text_center()
        .truncate()
        .text_color(rgb(colors().muted))
        .child(format!("No results for \u{201c}{query}\u{201d}"))
}

/// The title over the rows of a group.
fn group_title(kind: GroupKind) -> Div {
    section_title(group_name(kind))
        .px(px(10.))
        .pt(px(10.))
        .pb(px(4.))
}

/// In upper case: gpui does not transform text.
fn group_name(kind: GroupKind) -> &'static str {
    match kind {
        GroupKind::Favorites => "FAVORITES",
        GroupKind::RecentTasks => "RECENT TASKS",
        GroupKind::Tasks => "TASKS",
        GroupKind::Lists => "LISTS",
        GroupKind::Folders => "FOLDERS",
        GroupKind::Spaces => "SPACES",
        GroupKind::Workspaces => "WORKSPACES",
        GroupKind::Actions => "ACTIONS",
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
    let tint: Hsla = rgb(colors().background).into();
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
        SearchResult::Task(task) => task_mark(&task.status),
        SearchResult::List(_) => icon_mark(IconName::List),
        SearchResult::Folder(_) => icon_mark(IconName::Folder),
        SearchResult::Space(found) => SpaceMarker::new(&found.space).into_any_element(),
        SearchResult::Workspace(workspace) => {
            WorkspaceMark::new(workspace).small().into_any_element()
        }
        SearchResult::Action(PaletteAction::GoToInbox) => icon_mark(IconName::Inbox),
    };
    div()
        .flex()
        .flex_none()
        .justify_center()
        .w(px(MARK_BOX))
        .child(mark)
}

/// The mark of a Task: the ring of its Status, as a row of the List view draws it.
fn task_mark(status: &Status) -> AnyElement {
    let done = if status.is_done() { 1. } else { 0. };
    let in_progress = status.kind == StatusKind::Custom;
    status_ring(status_color(status.color.as_deref()), done, in_progress).into_any_element()
}

/// The mark of a kind that has no mark of its own to show: its icon.
fn icon_mark(icon: IconName) -> AnyElement {
    Icon::new(icon)
        .size(px(ICON_SIZE))
        .text_color(rgb(colors().text_secondary))
        .into_any_element()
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
        .text_color(rgb(colors().muted))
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
