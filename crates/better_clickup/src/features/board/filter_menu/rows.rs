//! What the panel of the Filter menu shows, top to bottom: the search field, then the priorities,
//! the assignees and the tags, each group under its title. The highlighted row is tinted, the tint
//! easing from one row to the next as the arrows or the pointer move it; a criterion picked wears a
//! check, which eases in as it is picked. Past its height the list scrolls, and follows the
//! highlight as the arrows move it.

use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, Context, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};

use super::panel::FilterPanel;
use super::shown::{Shown, ShownCriterion, criterion_label};
use crate::app::PriorityFlag;
use crate::components::{Avatar, KeyCap, TextField, section_title, status_dot};
use crate::features::board::task_parts::{priority_color, small_unassigned_mark};
use crate::session::Criterion;
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::{HIGHLIGHT, ease_control, eased};
use crate::theme::palette::{colors, status_color};

pub const PANEL_WIDTH: f32 = 280.;
const PADDING: f32 = 6.;
const SEARCH_HEIGHT: f32 = 40.;
const TITLE_HEIGHT: f32 = 28.;
const ROW_HEIGHT: f32 = 34.;
/// The line that says no criterion matches, in place of the rows.
const NOTE_HEIGHT: f32 = 36.;
/// Past this height the list scrolls.
const MAX_LIST_HEIGHT: f32 = 380.;
/// The edge of the panel, above and below.
const EDGES: f32 = 2.;
/// The box the mark of a row is centred in, as wide as the widest of them, so that the names line
/// up from one group to the next.
const MARK_BOX: f32 = 22.;
const AVATAR_SIDE: f32 = 20.;
const ICON_SIZE: f32 = 15.;
const CHECK_SIZE: f32 = 14.;
/// The box the Enter hint of a row is centred in.
const HINT_BOX: f32 = 22.;

/// One line of the list, as high as [`Line::height`] says, so that the panel knows its height
/// before it draws.
enum Line<'a> {
    Title(&'static str),
    Criterion {
        shown: &'a ShownCriterion,
        /// Where the criterion is listed, counting across the groups.
        index: usize,
    },
    Note(SharedString),
}

impl Line<'_> {
    fn height(&self) -> f32 {
        match self {
            Self::Title(_) => TITLE_HEIGHT,
            Self::Criterion { .. } => ROW_HEIGHT,
            Self::Note(_) => NOTE_HEIGHT,
        }
    }
}

/// The lines of the list: the criteria, a title before the first of each group, or that the query
/// keeps none.
fn lines(shown: &Shown) -> Vec<Line<'_>> {
    if shown.len() == 0 {
        let note = format!("Nothing matches \u{201c}{}\u{201d}", shown.query());
        return vec![Line::Note(note.into())];
    }
    let mut lines = Vec::with_capacity(shown.len() + 3);
    let mut group: Option<&Criterion> = None;
    for (index, shown) in shown.criteria().iter().enumerate() {
        if !group.is_some_and(|group| group.is_alike(&shown.criterion)) {
            lines.push(Line::Title(group_name(&shown.criterion)));
            group = Some(&shown.criterion);
        }
        lines.push(Line::Criterion { shown, index });
    }
    lines
}

/// The title of the group `criterion` is listed in.
fn group_name(criterion: &Criterion) -> &'static str {
    match criterion {
        Criterion::Priority(_) => "PRIORITY",
        Criterion::Assignee(_) => "ASSIGNEE",
        Criterion::Tag(_) => "TAG",
    }
}

/// How high the panel is for what it lists: the panel fills the box its layout gives it, rather
/// than set its height from its content.
pub fn panel_height(shown: &Shown) -> f32 {
    EDGES + PADDING + SEARCH_HEIGHT + list_height(&lines(shown))
}

/// How high the list is: its lines and the space around them, up to the height past which it
/// scrolls.
fn list_height(lines: &[Line]) -> f32 {
    let content: f32 = lines.iter().map(Line::height).sum();
    (PADDING + content + PADDING).min(MAX_LIST_HEIGHT)
}

/// Scrolls the list just enough to show the criterion listed at `index`, as an arrow key moved
/// the highlight to it. The first of a group shows under its title.
pub(super) fn show_criterion(shown: &Shown, index: usize, scroll: &ScrollHandle) {
    let lines = lines(shown);
    let Some(line) = lines
        .iter()
        .position(|line| matches!(line, Line::Criterion { index: at, .. } if *at == index))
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
        .child(TextField::new("filter-menu-search", query))
}

/// The lines of the list, the criterion at `highlighted` tinted.
pub(super) fn criterion_list(
    shown: &Shown,
    highlighted: usize,
    scroll: &ScrollHandle,
    window: &mut Window,
    cx: &mut Context<FilterPanel>,
) -> Stateful<Div> {
    let lines = lines(shown);
    let list = div()
        .id("filter-menu-criteria")
        .flex_none()
        .h(px(list_height(&lines)))
        .overflow_y_scroll()
        .track_scroll(scroll)
        // A press on a row leaves the keyboard in the search field.
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .p(px(PADDING));
    list.children(lines.into_iter().map(|line| match line {
        Line::Title(title) => group_title(title).into_any_element(),
        Line::Criterion { shown, index } => {
            criterion_row(shown, index, index == highlighted, window, cx).into_any_element()
        }
        Line::Note(text) => note(text).into_any_element(),
    }))
}

/// The title over a group of criteria.
fn group_title(title: &'static str) -> Div {
    section_title(title)
        .flex_none()
        .flex()
        .items_end()
        .h(px(TITLE_HEIGHT))
        .px(px(10.))
        .pb(px(6.))
}

/// A line of muted words in place of rows.
fn note(text: SharedString) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(NOTE_HEIGHT))
        .px(px(10.))
        .text_color(rgb(colors().muted))
        .child(div().min_w_0().truncate().child(text))
}

/// The row of a criterion, the `index`th shown: its mark, its name, the check of one picked, and
/// the Enter hint while it is highlighted. The pointer moving over it highlights it, and a click
/// picks it or takes it off.
fn criterion_row(
    shown: &ShownCriterion,
    index: usize,
    highlighted: bool,
    window: &mut Window,
    cx: &mut Context<FilterPanel>,
) -> Stateful<Div> {
    // Keyed by criterion: the tint follows the row as the query moves it.
    let name = row_name(&shown.criterion);
    let id = ElementId::Name(name.clone());
    let lit = f32::from(u8::from(highlighted));
    let lit = transition((id.clone(), "lit"), lit, eased(HIGHLIGHT), window, cx);
    let picked = f32::from(u8::from(shown.picked));
    let check = ease_control((id.clone(), "check"), picked, window, cx);
    let tint: Hsla = rgb(colors().hover).into();
    h_flex()
        .id(id)
        .debug_selector(move || name.to_string())
        .flex_none()
        .h(px(ROW_HEIGHT))
        .gap(px(10.))
        .px(px(10.))
        .rounded(px(RADIUS_ROW))
        .bg(tint.opacity(lit))
        .cursor_pointer()
        .on_mouse_move(cx.listener(move |panel, _, _, cx| panel.highlight(index, cx)))
        .on_click(cx.listener(move |panel, _, _, cx| panel.toggle_at(index, cx)))
        .child(mark(&shown.criterion))
        .child(label(shown))
        .child(check_mark(check))
        .child(enter_hint(lit))
}

/// What tells the row of `criterion` from the others, and names it in tests.
fn row_name(criterion: &Criterion) -> SharedString {
    match criterion {
        Criterion::Assignee(Some(user)) => format!("filter-assignee-{}", user.id).into(),
        Criterion::Tag(Some(tag)) => format!("filter-tag-{}", tag.name.to_ascii_lowercase()).into(),
        Criterion::Priority(Some(_)) => {
            format!("filter-priority-{}", criterion_label(criterion)).into()
        }
        Criterion::Priority(None) => "filter-no-priority".into(),
        Criterion::Assignee(None) => "filter-unassigned".into(),
        Criterion::Tag(None) => "filter-no-tag".into(),
    }
}

/// The name of a criterion, stronger once it is picked, cut with an ellipsis when the row is too
/// short.
fn label(shown: &ShownCriterion) -> Div {
    let weight = if shown.picked {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::MEDIUM
    };
    let name = SharedString::from(criterion_label(&shown.criterion).to_owned());
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .font_weight(weight)
        .child(name)
}

/// The flag of a priority, the avatar of a person or the dot of a tag, as the cards show them, or
/// what stands for a Task that has none.
fn mark(criterion: &Criterion) -> Div {
    let icon = |icon: Icon, color: u32| -> AnyElement {
        icon.size(px(ICON_SIZE))
            .text_color(rgb(color))
            .into_any_element()
    };
    let mark = match criterion {
        Criterion::Priority(Some(priority)) => {
            icon(Icon::new(PriorityFlag::Filled), priority_color(*priority))
        }
        Criterion::Priority(None) => icon(Icon::new(PriorityFlag::Hollow), colors().muted),
        Criterion::Assignee(Some(user)) => {
            Avatar::for_user(user, px(AVATAR_SIDE)).into_any_element()
        }
        Criterion::Assignee(None) => small_unassigned_mark().into_any_element(),
        Criterion::Tag(Some(tag)) => {
            status_dot(status_color(tag.background.as_deref())).into_any_element()
        }
        Criterion::Tag(None) => icon(Icon::new(IconName::Tag), colors().muted),
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(MARK_BOX))
        .child(mark)
}

/// The check of a criterion picked, as visible as `shown` from 0 to 1.
fn check_mark(shown: f32) -> Div {
    div().flex_none().opacity(shown).child(
        Icon::new(IconName::Check)
            .size(px(CHECK_SIZE))
            .text_color(rgb(colors().accent)),
    )
}

/// The key that picks the highlighted criterion, as visible as `shown` from 0 to 1.
fn enter_hint(shown: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .justify_center()
        .w(px(HINT_BOX))
        .opacity(shown)
        .child(KeyCap::new("\u{21b5}").outlined())
}
