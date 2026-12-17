//! What the panel of the assignee menu shows, top to bottom: the search field, then the assignees
//! and the other members of the List, each group under its title. The highlighted row is tinted,
//! the tint easing from one row to the next as the arrows or the pointer move it; an assignee wears
//! the red cross that unassigns them, which pops in as they are assigned. Past its height the list
//! scrolls, and follows the highlight as the arrows move it.

use clickup::User;
use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, Context, Div, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement as _, ParentElement as _, ScrollHandle, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};

use super::panel::AssigneePanel;
use super::people::{MembersState, Shown};
use crate::components::{Avatar, KeyCap, Skeleton, TextField, section_title};
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::{CONTROL, HIGHLIGHT, POP, eased, fade_in};
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

pub const PANEL_WIDTH: f32 = 280.;
const PADDING: f32 = 6.;
const SEARCH_HEIGHT: f32 = 40.;
const TITLE_HEIGHT: f32 = 28.;
const ROW_HEIGHT: f32 = 36.;
/// A line that stands for rows: members loading, or that none matches.
const NOTE_HEIGHT: f32 = 36.;
/// How many placeholder rows stand for the members while they load.
const PLACEHOLDER_ROWS: usize = 3;
/// What tells the list of people in a test.
pub const PEOPLE_SELECTOR: &str = "assignee-menu-people";
/// Past this height the list scrolls.
const MAX_LIST_HEIGHT: f32 = 320.;
/// The edge of the panel, above and below.
const EDGES: f32 = 2.;
const AVATAR_SIDE: f32 = 24.;
/// The red cross on the avatar of an assignee, its white ring included, and its stroke.
const BADGE_SIDE: f32 = 14.;
const BADGE_RING: f32 = 2.;
const BADGE_ICON_SIZE: f32 = 8.;
/// How far the cross sits out of the corner of the avatar.
const BADGE_OFFSET: f32 = -3.;
/// How small the cross starts as it pops in, as a share of its size.
const BADGE_START: f32 = 0.4;
/// The box the Enter hint of a row is centred in.
const HINT_BOX: f32 = 22.;
const PLACEHOLDER_WIDTHS: [f32; PLACEHOLDER_ROWS] = [132., 104., 120.];
const PLACEHOLDER_BAR_HEIGHT: f32 = 10.;

/// One line of the list, as high as [`Line::height`] says, so that the panel knows its height
/// before it draws.
enum Line<'a> {
    Title(&'static str),
    Person {
        user: &'a User,
        /// Where the person is listed, counting from the first assignee down.
        index: usize,
        assigned: bool,
    },
    Placeholder(usize),
    Note(SharedString),
}

impl Line<'_> {
    fn height(&self) -> f32 {
        match self {
            Self::Title(_) => TITLE_HEIGHT,
            Self::Person { .. } | Self::Placeholder(_) => ROW_HEIGHT,
            Self::Note(_) => NOTE_HEIGHT,
        }
    }
}

/// The lines of the list: the assignees under their title, then the other members under theirs,
/// or what stands for them.
fn lines(shown: &Shown) -> Vec<Line<'_>> {
    let assigned = shown.assigned();
    let mut lines = Vec::with_capacity(shown.len() + 2);
    if !assigned.is_empty() {
        lines.push(Line::Title("ASSIGNED"));
        lines.extend(
            assigned
                .iter()
                .enumerate()
                .map(|(index, user)| Line::Person {
                    user,
                    index,
                    assigned: true,
                }),
        );
    }
    match shown.members() {
        MembersState::Loading => {
            lines.push(Line::Title("PEOPLE"));
            lines.extend((0..PLACEHOLDER_ROWS).map(Line::Placeholder));
        }
        MembersState::Failed => {
            lines.push(Line::Note("Could not load the members of this List".into()));
        }
        MembersState::Loaded if !shown.others().is_empty() => {
            lines.push(Line::Title("PEOPLE"));
            lines.extend(
                shown
                    .others()
                    .iter()
                    .enumerate()
                    .map(|(index, user)| Line::Person {
                        user,
                        index: assigned.len() + index,
                        assigned: false,
                    }),
            );
        }
        MembersState::Loaded if assigned.is_empty() => lines.push(Line::Note(no_match(shown))),
        MembersState::Loaded => {}
    }
    lines
}

/// That nobody has the name typed, or that the List has nobody to assign.
fn no_match(shown: &Shown) -> SharedString {
    if shown.query().is_empty() {
        "Nobody to assign in this List".into()
    } else {
        format!("Nobody matches \u{201c}{}\u{201d}", shown.query()).into()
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

/// Scrolls the list just enough to show the person listed at `index`, as an arrow key moved the
/// highlight to them. The first person shows under the title of their group.
pub(super) fn show_person(shown: &Shown, index: usize, scroll: &ScrollHandle) {
    let lines = lines(shown);
    let Some(line) = lines
        .iter()
        .position(|line| matches!(line, Line::Person { index: at, .. } if *at == index))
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
        .child(TextField::new("assignee-menu-search", query))
}

/// The lines of the list, the person at `highlighted` tinted.
pub(super) fn people_list(
    shown: &Shown,
    highlighted: usize,
    scroll: &ScrollHandle,
    window: &mut Window,
    cx: &mut Context<AssigneePanel>,
) -> Stateful<Div> {
    let lines = lines(shown);
    let height = list_height(&lines);
    let mut list = div()
        .id("assignee-menu-people")
        .debug_selector(|| PEOPLE_SELECTOR.to_owned())
        .flex_none()
        .h(px(height))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .p(px(PADDING));
    for line in lines {
        list = list.child(match line {
            Line::Title(title) => group_title(title).into_any_element(),
            Line::Person {
                user,
                index,
                assigned,
            } => {
                let row = PersonRow {
                    user,
                    index,
                    assigned,
                    me: shown.is_me(user),
                    highlighted: index == highlighted,
                };
                row.render(window, cx)
            }
            Line::Placeholder(place) => placeholder_row(place).into_any_element(),
            Line::Note(text) => note(text).into_any_element(),
        });
    }
    list
}

/// The title over a group of people.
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

/// A row standing for a member while the members load: a disc and a bar that pulse.
fn placeholder_row(place: usize) -> Div {
    let width = PLACEHOLDER_WIDTHS[place % PLACEHOLDER_ROWS];
    h_flex()
        .flex_none()
        .h(px(ROW_HEIGHT))
        .gap(px(10.))
        .px(px(8.))
        .child(Skeleton::new().size(px(AVATAR_SIDE)).rounded_full())
        .child(
            Skeleton::new()
                .w(px(width))
                .h(px(PLACEHOLDER_BAR_HEIGHT))
                .rounded_full(),
        )
}

/// The row of a person: their avatar, with the red cross of an assignee, their name, and the
/// Enter hint while it is highlighted. The pointer moving over it highlights it, and a click
/// assigns or unassigns them.
struct PersonRow<'a> {
    user: &'a User,
    index: usize,
    assigned: bool,
    /// Whether the person is the user the board acts for.
    me: bool,
    highlighted: bool,
}

impl PersonRow<'_> {
    fn render(self, window: &mut Window, cx: &mut Context<AssigneePanel>) -> AnyElement {
        // Keyed by person: the tint follows them as they move from one group to the other.
        let id = ElementId::Name(SharedString::from(format!("assignee-{}", self.user.id)));
        let tint: Hsla = rgb(colors().hover).into();
        // Transparent as the tint itself, so that only its opacity eases.
        let fill_target = if self.highlighted {
            tint
        } else {
            tint.opacity(0.)
        };
        let hint_target = if self.highlighted { 1. } else { 0. };
        let fill = transition(
            (id.clone(), "fill"),
            fill_target,
            eased(HIGHLIGHT),
            window,
            cx,
        );
        let hint = transition(
            (id.clone(), "hint"),
            hint_target,
            eased(HIGHLIGHT),
            window,
            cx,
        );
        let index = self.index;
        let row = h_flex()
            .id(id.clone())
            .flex_none()
            .h(px(ROW_HEIGHT))
            .gap(px(10.))
            .px(px(8.))
            .rounded(px(RADIUS_ROW))
            .bg(fill)
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |panel, _, _, cx| panel.highlight(index, cx)))
            .on_click(cx.listener(move |panel, _, _, cx| panel.toggle_at(index, cx)))
            .child(person_avatar(self.user, self.assigned))
            .child(name(self.user, self.assigned))
            .when(self.me, |row| row.child(you_tag()))
            .child(enter_hint(hint));
        // A person comes into their new group as they are assigned or unassigned.
        let group = u64::from(self.assigned);
        let entrance = format!("assignee-in-{}", self.user.id);
        fade_in(row, ElementId::NamedInteger(entrance.into(), group)).into_any_element()
    }
}

/// The avatar of `user`, and the red cross of an assignee at its corner.
fn person_avatar(user: &User, assigned: bool) -> Div {
    div()
        .relative()
        .flex_none()
        .child(Avatar::for_user(user, px(AVATAR_SIDE)))
        .when(assigned, |avatar| avatar.child(unassign_badge(&user.id)))
}

/// The red cross that tells a click unassigns the person, which pops in as they are assigned.
fn unassign_badge(user_id: &str) -> impl gpui_kit::IntoElement {
    div()
        .absolute()
        .right(px(BADGE_OFFSET))
        .bottom(px(BADGE_OFFSET))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded_full()
        .border(px(BADGE_RING))
        .border_color(rgb(colors().surface))
        .bg(rgb(colors().danger))
        .text_color(rgb(colors().on_accent))
        .child(Icon::new(IconName::Close).size(px(BADGE_ICON_SIZE)))
        .with_animation(
            ElementId::Name(SharedString::from(format!("assignee-badge-{user_id}"))),
            Animation::new(CONTROL).with_easing(|progress| POP.sample(progress)),
            |badge, delta| {
                let side = BADGE_SIDE * (BADGE_START + (1. - BADGE_START) * delta);
                badge.size(px(side)).opacity(delta.clamp(0., 1.))
            },
        )
}

/// The name of `user`, stronger for an assignee, cut with an ellipsis when the row is too short.
fn name(user: &User, assigned: bool) -> Div {
    let weight = if assigned {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::MEDIUM
    };
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .font_weight(weight)
        .child(SharedString::from(user.username.clone()))
}

/// The tag of the user the board acts for.
fn you_tag() -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .rounded_full()
        .bg(rgb(colors().background))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().text_secondary))
        .child("You")
}

/// The key that assigns or unassigns the highlighted person, as visible as `shown` from 0 to 1.
fn enter_hint(shown: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .justify_center()
        .w(px(HINT_BOX))
        .opacity(shown)
        .child(KeyCap::new("\u{21b5}").outlined())
}
