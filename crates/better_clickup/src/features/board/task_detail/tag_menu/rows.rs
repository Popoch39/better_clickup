//! What the panel of the tag menu shows, top to bottom: the search field, then the tags of the Task
//! and the other tags of its Space, each group under its title. The highlighted row is tinted, the
//! tint easing from one row to the next as the arrows or the pointer move it; a tag of the Task
//! wears a check, which eases in as it is given. Past its height the list scrolls, and follows the
//! highlight as the arrows move it.

use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, Context, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};

use super::panel::TagPanel;
use super::shown::{Shown, ShownTag, TagsState};
use crate::components::{KeyCap, Skeleton, TextField, section_title, status_dot};
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::{HIGHLIGHT, ease_control, eased, fade_in};
use crate::theme::palette::{colors, status_color};

pub const PANEL_WIDTH: f32 = 260.;
const PADDING: f32 = 6.;
const SEARCH_HEIGHT: f32 = 40.;
const TITLE_HEIGHT: f32 = 28.;
const ROW_HEIGHT: f32 = 34.;
/// A line that stands for rows: tags loading, or that none matches.
const NOTE_HEIGHT: f32 = 36.;
/// How many placeholder rows stand for the tags while they load.
const PLACEHOLDER_ROWS: usize = 3;
const PLACEHOLDER_WIDTHS: [f32; PLACEHOLDER_ROWS] = [96., 72., 84.];
const PLACEHOLDER_BAR_HEIGHT: f32 = 10.;
/// Past this height the list scrolls.
const MAX_LIST_HEIGHT: f32 = 300.;
/// The edge of the panel, above and below.
const EDGES: f32 = 2.;
const CHECK_SIZE: f32 = 14.;
/// The box the Enter hint of a row is centred in.
const HINT_BOX: f32 = 22.;

/// One line of the list, as high as [`Line::height`] says, so that the panel knows its height
/// before it draws.
enum Line<'a> {
    Title(&'static str),
    Tag {
        tag: &'a ShownTag,
        /// Where the tag is listed, counting from the first tag of the Task down.
        index: usize,
        tagged: bool,
    },
    Placeholder(usize),
    Note(SharedString),
}

impl Line<'_> {
    fn height(&self) -> f32 {
        match self {
            Self::Title(_) => TITLE_HEIGHT,
            Self::Tag { .. } | Self::Placeholder(_) => ROW_HEIGHT,
            Self::Note(_) => NOTE_HEIGHT,
        }
    }
}

/// The lines of the list: the tags of the Task under their title, then the other tags of its
/// Space under theirs, or what stands for them.
fn lines(shown: &Shown) -> Vec<Line<'_>> {
    let tagged = shown.tagged();
    let mut lines = Vec::with_capacity(shown.len() + 2);
    if !tagged.is_empty() {
        lines.push(Line::Title("ON THIS TASK"));
        lines.extend(tagged.iter().enumerate().map(|(index, tag)| Line::Tag {
            tag,
            index,
            tagged: true,
        }));
    }
    match shown.state() {
        TagsState::Loading => {
            lines.push(Line::Title("TAGS"));
            lines.extend((0..PLACEHOLDER_ROWS).map(Line::Placeholder));
        }
        TagsState::Failed => {
            lines.push(Line::Note("Could not load the tags of this Space".into()));
        }
        TagsState::Loaded if !shown.others().is_empty() => {
            lines.push(Line::Title("TAGS"));
            lines.extend(
                shown
                    .others()
                    .iter()
                    .enumerate()
                    .map(|(index, tag)| Line::Tag {
                        tag,
                        index: tagged.len() + index,
                        tagged: false,
                    }),
            );
        }
        TagsState::Loaded if tagged.is_empty() => lines.push(Line::Note(no_match(shown))),
        TagsState::Loaded => {}
    }
    lines
}

/// That no tag has the name typed, or that the Space has no tag.
fn no_match(shown: &Shown) -> SharedString {
    if shown.query().is_empty() {
        "No tags in this Space".into()
    } else {
        format!("No tag matches \u{201c}{}\u{201d}", shown.query()).into()
    }
}

/// How high the panel is for what it lists: the panel fills the box its layout gives it, rather
/// than set its height from its content.
pub fn panel_height(shown: &Shown) -> f32 {
    EDGES + PADDING + SEARCH_HEIGHT + list_height(&lines(shown))
}

/// How high the list is: its lines and the space under them, up to the height past which it
/// scrolls.
fn list_height(lines: &[Line]) -> f32 {
    let content: f32 = lines.iter().map(Line::height).sum();
    (PADDING + content + PADDING).min(MAX_LIST_HEIGHT)
}

/// Scrolls the list just enough to show the tag listed at `index`, as an arrow key moved the
/// highlight to it. The first tag of a group shows under its title.
pub(super) fn show_tag(shown: &Shown, index: usize, scroll: &ScrollHandle) {
    let lines = lines(shown);
    let Some(line) = lines
        .iter()
        .position(|line| matches!(line, Line::Tag { index: at, .. } if *at == index))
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
        .child(TextField::new("tag-menu-search", query))
}

/// The lines of the list, the tag at `highlighted` tinted.
pub(super) fn tag_list(
    shown: &Shown,
    highlighted: usize,
    scroll: &ScrollHandle,
    window: &mut Window,
    cx: &mut Context<TagPanel>,
) -> Stateful<Div> {
    let lines = lines(shown);
    let height = list_height(&lines);
    let mut list = div()
        .id("tag-menu-tags")
        .flex_none()
        .h(px(height))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .p(px(PADDING));
    for line in lines {
        list = list.child(match line {
            Line::Title(title) => group_title(title).into_any_element(),
            Line::Tag { tag, index, tagged } => TagRow {
                tag,
                index,
                tagged,
                highlighted: index == highlighted,
            }
            .render(window, cx),
            Line::Placeholder(place) => placeholder_row(place).into_any_element(),
            Line::Note(text) => note(text).into_any_element(),
        });
    }
    list
}

/// The title over a group of tags.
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

/// A row standing for a tag while the tags load: a dot and a bar that pulse.
fn placeholder_row(place: usize) -> Div {
    let width = PLACEHOLDER_WIDTHS[place % PLACEHOLDER_ROWS];
    h_flex()
        .flex_none()
        .h(px(ROW_HEIGHT))
        .gap(px(10.))
        .px(px(10.))
        .child(Skeleton::new().size(px(8.)).rounded_full())
        .child(
            Skeleton::new()
                .w(px(width))
                .h(px(PLACEHOLDER_BAR_HEIGHT))
                .rounded_full(),
        )
}

/// The row of a tag: its colour, its name, the check of a tag of the Task, and the Enter hint
/// while it is highlighted. The pointer moving over it highlights it, and a click gives the Task
/// the tag or takes it off.
struct TagRow<'a> {
    tag: &'a ShownTag,
    index: usize,
    tagged: bool,
    highlighted: bool,
}

impl TagRow<'_> {
    fn render(self, window: &mut Window, cx: &mut Context<TagPanel>) -> AnyElement {
        // Keyed by tag: the tint follows it as it moves from one group to the other.
        let id = ElementId::Name(SharedString::from(format!("tag-{}", self.tag.name)));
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
            if self.tagged { 1. } else { 0. },
            window,
            cx,
        );
        let index = self.index;
        let weight = if self.tagged {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        };
        let row = h_flex()
            .id(id)
            .flex_none()
            .h(px(ROW_HEIGHT))
            .gap(px(10.))
            .px(px(10.))
            .rounded(px(RADIUS_ROW))
            .bg(fill)
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |panel, _, _, cx| panel.highlight(index, cx)))
            .on_click(cx.listener(move |panel, _, _, cx| panel.toggle_at(index, cx)))
            .child(status_dot(status_color(self.tag.color.as_deref())))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(weight)
                    .child(SharedString::from(self.tag.name.clone())),
            )
            .child(check_mark(check))
            .child(enter_hint(hint));
        // A tag comes into its new group as it is given or taken off.
        let entrance = format!("tag-in-{}", self.tag.name);
        fade_in(
            row,
            ElementId::NamedInteger(entrance.into(), u64::from(self.tagged)),
        )
        .into_any_element()
    }
}

/// The check of a tag of the Task, as visible as `shown` from 0 to 1.
fn check_mark(shown: f32) -> Div {
    div().flex_none().opacity(shown).child(
        Icon::new(IconName::Check)
            .size(px(CHECK_SIZE))
            .text_color(rgb(colors().accent)),
    )
}

/// The key that gives or takes off the highlighted tag, as visible as `shown` from 0 to 1.
fn enter_hint(shown: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .justify_center()
        .w(px(HINT_BOX))
        .opacity(shown)
        .child(KeyCap::new("\u{21b5}").outlined())
}
