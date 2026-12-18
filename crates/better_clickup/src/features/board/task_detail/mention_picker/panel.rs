//! The panel of the Mention picker, under the "@" being typed: the members of the List, then the
//! User groups of the Workspace, as far as the query keeps them, the one highlighted tinted. It
//! comes down out of the "@" as it opens and fades away as it closes, on the design's curve. A
//! view of its own, which the composer holds; not cached, as the other popovers of the Task, see
//! [`sized_panel`](super::super::popover_surface::sized_panel).

use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, Context, Div, ElementId, EventEmitter, FontWeight,
    Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled as _,
    Task, Window, div, point, px, rgb,
};

use super::choices::{Choice, Choices};
use crate::components::{Avatar, KeyCap};
use crate::features::board::task_detail::assignee_menu::MembersState;
use crate::features::board::task_detail::popover_surface::{enter, surface};
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::{EASE, HIGHLIGHT, QUICK, eased};
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const PANEL_WIDTH: f32 = 260.;
const PADDING: f32 = 6.;
const ROW_HEIGHT: f32 = 34.;
/// A line of muted words: the members loading, or that nobody matches.
const NOTE_HEIGHT: f32 = 34.;
/// Past this height the list scrolls.
const MAX_LIST_HEIGHT: f32 = 280.;
/// The edge of the panel, above and below.
const EDGES: f32 = 2.;
const AVATAR_SIDE: f32 = 22.;
const GROUP_ICON_SIZE: f32 = 12.;
/// The box the Enter hint of a row is centred in.
const HINT_BOX: f32 = 22.;
/// How far up the panel goes as it fades away, back into the "@".
const LEAVE_OFFSET: f32 = 4.;

/// That the user picked `0` in the panel, with the pointer.
pub struct MentionPicked(pub Choice);

impl EventEmitter<MentionPicked> for MentionPanel {}

pub struct MentionPanel {
    choices: Choices,
    highlighted: usize,
    open: bool,
    /// Tells one opening from the next, so that each plays its entrance and its exit.
    openings: u64,
    /// While the panel fades away after it closed; dropping it ends the fade at once.
    leaving: Option<Task<()>>,
    /// The scroll of the list, which follows the highlight as the arrow keys move it.
    scroll: ScrollHandle,
}

impl MentionPanel {
    pub fn new() -> Self {
        Self {
            choices: Choices::default(),
            highlighted: 0,
            open: false,
            openings: 0,
            leaving: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the panel is to be drawn: open, or fading away.
    pub fn is_shown(&self) -> bool {
        self.open || self.leaving.is_some()
    }

    /// Where the panel lies: as high as what it lists, up to the height past which it scrolls.
    pub fn layout(&self) -> StyleRefinement {
        StyleRefinement::default()
            .w(px(PANEL_WIDTH))
            .h(px(EDGES + list_height(&lines(&self.choices))))
    }

    /// Opens on `choices`, the first highlighted.
    pub fn open(&mut self, choices: Choices, cx: &mut Context<Self>) {
        self.open = true;
        self.openings += 1;
        self.leaving = None;
        self.choices = choices;
        self.highlighted = 0;
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// Shows `choices` instead, as the query or the members changed: the highlight goes back to
    /// the first of them when they differ.
    pub fn show(&mut self, choices: Choices, cx: &mut Context<Self>) {
        if choices != self.choices {
            self.choices = choices;
            self.highlighted = 0;
            self.scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }
    }

    /// Closes, fading away unless motion is reduced.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.leaving = (!cx.reduce_motion()).then(|| {
            cx.spawn(async move |panel, cx| {
                cx.background_executor().timer(QUICK).await;
                // A panel already released has nothing left to fade.
                panel
                    .update(cx, |panel, cx| {
                        panel.leaving = None;
                        cx.notify();
                    })
                    .ok();
            })
        });
        cx.notify();
    }

    /// The choice highlighted, if any is shown.
    pub fn highlighted(&self) -> Option<&Choice> {
        self.choices.get(self.highlighted)
    }

    /// Moves the highlight `step` choices, round from one end to the other.
    pub fn step(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.choices.len();
        if count == 0 {
            return;
        }
        let next = (self.highlighted as isize + step).rem_euclid(count as isize) as usize;
        self.highlight(next, cx);
        self.scroll.scroll_to_item(next);
    }

    /// Highlights the choice at `index`, as the pointer moves over it.
    fn highlight(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.choices.len() && self.highlighted != index {
            self.highlighted = index;
            cx.notify();
        }
    }

    /// Picks the choice at `index`, unless the panel is fading away.
    fn pick_at(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        if let Some(choice) = self.choices.get(index) {
            cx.emit(MentionPicked(choice.clone()));
        }
    }
}

impl Render for MentionPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.list(window, cx);
        let surface = surface().child(list);
        if self.open {
            return enter(surface, "mention-picker-enter", self.openings).into_any_element();
        }
        leave(surface, self.openings).into_any_element()
    }
}

impl MentionPanel {
    /// The rows of the choices, then a note when the members are not there or nobody matches.
    fn list(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lines = lines(&self.choices);
        let mut list = div()
            .id("mention-picker-choices")
            .flex_none()
            .h(px(list_height(&lines)))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p(px(PADDING));
        for line in lines {
            list = list.child(match line {
                Line::Choice(index) => self.row(index, window, cx),
                Line::Note(text) => note(text).into_any_element(),
            });
        }
        list
    }

    /// The row of the choice at `index`: its avatar, or the mark of a User group, its name, and
    /// the Enter hint while it is highlighted. The pointer over it highlights it, and pressing it
    /// picks it, before the field could lose the keyboard.
    fn row(&self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(choice) = self.choices.get(index) else {
            return div().into_any_element();
        };
        let id = ElementId::Name(format!("mention-choice-{}", choice.key()).into());
        let highlighted = index == self.highlighted;
        let tint: Hsla = rgb(colors().hover).into();
        let fill = transition(
            (id.clone(), "fill"),
            if highlighted { tint } else { tint.opacity(0.) },
            eased(HIGHLIGHT),
            window,
            cx,
        );
        let hint = transition(
            (id.clone(), "hint"),
            if highlighted { 1. } else { 0. },
            eased(HIGHLIGHT),
            window,
            cx,
        );
        h_flex()
            .id(id)
            .flex_none()
            .h(px(ROW_HEIGHT))
            .gap(px(10.))
            .px(px(8.))
            .rounded(px(RADIUS_ROW))
            .bg(fill)
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |panel, _, _, cx| panel.highlight(index, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |panel, _, _, cx| {
                    cx.stop_propagation();
                    panel.pick_at(index, cx);
                }),
            )
            .child(choice_mark(choice))
            .child(choice_name(choice))
            .when(matches!(choice, Choice::UserGroup(_)), |row| {
                row.child(group_tag())
            })
            .child(enter_hint(hint))
            .into_any_element()
    }
}

/// One line of the list, as high as [`Line::height`] says, so that the panel knows its height
/// before it draws.
enum Line {
    /// The choice at this index.
    Choice(usize),
    Note(SharedString),
}

impl Line {
    fn height(&self) -> f32 {
        match self {
            Self::Choice(_) => ROW_HEIGHT,
            Self::Note(_) => NOTE_HEIGHT,
        }
    }
}

fn lines(choices: &Choices) -> Vec<Line> {
    let mut lines: Vec<Line> = (0..choices.len()).map(Line::Choice).collect();
    match choices.members() {
        MembersState::Loading => lines.push(Line::Note("Loading the members\u{2026}".into())),
        MembersState::Failed => {
            lines.push(Line::Note("Could not load the members of this List".into()));
        }
        MembersState::Loaded if choices.is_empty() => {
            lines.push(Line::Note("Nobody to mention by that name".into()));
        }
        MembersState::Loaded => {}
    }
    lines
}

/// How high the list is: its lines and the space around them, up to the height past which it
/// scrolls.
fn list_height(lines: &[Line]) -> f32 {
    let content: f32 = lines.iter().map(Line::height).sum();
    (PADDING + content + PADDING).min(MAX_LIST_HEIGHT)
}

/// `surface` fading away and going back up into the "@", over [`QUICK`] on the design's curve.
/// A press on it picks nothing: the panel is closed.
fn leave(surface: Div, opening: u64) -> impl IntoElement {
    surface.with_animation(
        ElementId::NamedInteger("mention-picker-leave".into(), opening),
        Animation::new(QUICK).with_easing(|progress| EASE.sample(progress)),
        |surface, delta| {
            surface
                .relative()
                .top(px(-LEAVE_OFFSET * delta))
                .opacity(1. - delta)
        },
    )
}

/// The avatar of a member, or the mark of a User group.
fn choice_mark(choice: &Choice) -> AnyElement {
    match choice {
        Choice::Member(user) => Avatar::for_user(user, px(AVATAR_SIDE)).into_any_element(),
        Choice::UserGroup(_) => div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(AVATAR_SIDE))
            .rounded_full()
            .bg(rgb(colors().background))
            .text_color(rgb(colors().accent))
            .child(Icon::new(IconName::Users).size(px(GROUP_ICON_SIZE)))
            .into_any_element(),
    }
}

/// The name of a choice, cut with an ellipsis when the row is too short.
fn choice_name(choice: &Choice) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .font_weight(FontWeight::MEDIUM)
        .child(SharedString::from(choice.name().to_owned()))
}

/// The tag that tells a User group from a member.
fn group_tag() -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .rounded_full()
        .bg(rgb(colors().background))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().text_secondary))
        .child("Group")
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

/// The key that picks the highlighted choice, as visible as `shown` from 0 to 1.
fn enter_hint(shown: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .justify_center()
        .w(px(HINT_BOX))
        .opacity(shown)
        .child(KeyCap::new("\u{21b5}").outlined())
}
