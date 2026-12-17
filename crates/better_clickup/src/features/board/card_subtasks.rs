//! The Subtasks of a Task on its card in the Board view: one small card each, nested at the foot
//! of the card of their parent, with the ring of its Status, its name and who it is assigned to.
//! A Subtask card opens its Subtask, not the parent, and its edge eases under the pointer.

use std::rc::Rc;

use clickup::{Status, Subtask, User};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};

use super::task_parts::status_ring;
use crate::components::{AvatarStack, PointerState};
use crate::theme::metrics::RADIUS_SMALL;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const GAP: f32 = 4.;
const MIN_HEIGHT: f32 = 30.;
const AVATAR_SIDE: f32 = 18.;
/// How many assignees a Subtask card shows before it counts the others.
const MAX_AVATARS: usize = 2;

/// Opens the Subtask of the given id.
pub type OpenSubtask = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// The Subtask cards of one Task; renders nothing for a Task without Subtasks.
#[derive(Default)]
pub struct CardSubtasks {
    cards: Vec<SubtaskCard>,
}

impl CardSubtasks {
    /// The cards of `subtasks`, which do nothing until [`Self::opening`] wires them.
    pub fn new(subtasks: &[Subtask]) -> Self {
        Self {
            cards: subtasks.iter().map(SubtaskCard::new).collect(),
        }
    }

    /// Opens a Subtask with `open` when its card is clicked, and rings the card of the
    /// `selected` Task.
    pub fn opening(mut self, open: &OpenSubtask, selected: Option<&str>) -> Self {
        for card in &mut self.cards {
            card.selected = selected == Some(card.task_id.as_ref());
            card.open = Some(Rc::clone(open));
        }
        self
    }

    /// The cards one under the other; none without Subtasks.
    pub fn into_element(self) -> Option<Div> {
        (!self.cards.is_empty()).then(|| v_flex().gap(px(GAP)).children(self.cards))
    }
}

/// The small card of one Subtask.
#[derive(IntoElement)]
struct SubtaskCard {
    id: ElementId,
    task_id: SharedString,
    name: SharedString,
    status: Status,
    assignees: Vec<User>,
    selected: bool,
    open: Option<OpenSubtask>,
}

impl SubtaskCard {
    fn new(subtask: &Subtask) -> Self {
        let task = &subtask.task;
        Self {
            id: ElementId::from(SharedString::from(format!("card-subtask-{}", task.id))),
            task_id: task.id.clone().into(),
            name: task.name.clone().into(),
            status: subtask.status.clone(),
            assignees: task.assignees.clone(),
            selected: false,
            open: None,
        }
    }

    /// The name, faded and struck through once the Subtask is done.
    fn name(&self) -> Div {
        let done = self.status.is_done();
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_color(rgb(if done {
                colors().muted
            } else {
                colors().text_strong
            }))
            .when(done, Div::line_through)
            .child(self.name.clone())
    }

    /// The edge the card eases towards: accent while its Subtask is open, stronger under the
    /// pointer.
    fn edge_target(&self, hovered: bool) -> Hsla {
        let edge = if self.selected {
            colors().accent
        } else if hovered {
            colors().border_strong
        } else {
            colors().border
        };
        rgb(edge).into()
    }
}

impl RenderOnce for SubtaskCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let edge_target = self.edge_target(pointer.hovered(cx));
        let edge = ease_control((self.id.clone(), "edge"), edge_target, window, cx);
        let fill: Hsla = rgb(colors().background).into();
        let assignees = (!self.assignees.is_empty()).then(|| {
            AvatarStack::new(&self.assignees, px(AVATAR_SIDE))
                .limit(MAX_AVATARS)
                .ring_color(fill)
        });
        let name = self.name();
        let task_id = self.task_id.clone();
        let content = h_flex()
            .items_center()
            .gap(px(8.))
            .child(status_ring(&self.status))
            .child(name)
            .children(assignees);
        let selector = self.id.to_string();
        pointer
            .attach(div().id(self.id))
            .debug_selector(move || selector)
            .min_h(px(MIN_HEIGHT))
            .flex()
            .items_center()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(RADIUS_SMALL))
            .border_1()
            .border_color(edge)
            .bg(fill)
            .text_size(px(SMALL_TEXT_SIZE))
            .when_some(self.open, |card, open| {
                card.cursor_pointer().on_click(move |_, window, cx| {
                    // The card of the parent opens its own Task on a click: this one is the
                    // Subtask's.
                    cx.stop_propagation();
                    open(&task_id, window, cx);
                })
            })
            .child(content)
    }
}
