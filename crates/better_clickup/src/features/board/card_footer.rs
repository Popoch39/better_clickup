//! The foot of a card, as ClickUp has it: the assignees of its Task on the left, then its due date,
//! the flag of its priority and its tags. A card that edits opens the date picker, the priority
//! menu and the tag menu from them, and offers the date, the priority and the tags its Task lacks
//! as faint icons after them, shown while the card is under the pointer.

use std::sync::Arc;

use clickup::Priority;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Selectable, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, px,
};

use super::empty_field_trigger::EmptyFieldTrigger;
use super::state::Board;
use super::task_detail::{DatesMenu, EditTarget, PriorityMenu, PriorityTrigger, TagMenu};
use crate::app::PriorityFlag;
use crate::components::{HoverSurface, Pill};
use crate::theme::metrics::RADIUS_SMALL;

const GAP: f32 = 6.;
/// The room around a value that opens its menu, which the pointer fills without moving it.
const VALUE_PADDING: f32 = 3.;

#[derive(IntoElement)]
pub struct CardFooter {
    card: ElementId,
    task_id: SharedString,
    assignees: AnyElement,
    due: Option<Pill>,
    priority: Option<Priority>,
    tags: Vec<Pill>,
    /// The board whose Task the date picker and the tag menu change, for a card that edits.
    board: Option<Entity<Board>>,
    /// The Task whose priority the flag sets, for a card that edits.
    priority_target: Option<EditTarget>,
    /// Whether the card is under the pointer, which shows the fields its Task lacks.
    hovered: bool,
}

impl CardFooter {
    /// The foot of the card `card` of the Task `task_id`, starting with `assignees`.
    pub fn new(card: &ElementId, task_id: SharedString, assignees: AnyElement) -> Self {
        Self {
            card: card.clone(),
            task_id,
            assignees,
            due: None,
            priority: None,
            tags: Vec::new(),
            board: None,
            priority_target: None,
            hovered: false,
        }
    }

    /// Shows the due date of the Task as `due`.
    pub fn due(mut self, due: Option<Pill>) -> Self {
        self.due = due;
        self
    }

    /// Shows the flag of `priority`, the priority of the Task.
    pub fn priority(mut self, priority: Option<Priority>) -> Self {
        self.priority = priority;
        self
    }

    /// Shows the tags of the Task as `tags`.
    pub fn tags(mut self, tags: Vec<Pill>) -> Self {
        self.tags = tags;
        self
    }

    /// Opens the date picker and the tag menu of the Task of `board`, from its due date and tags
    /// or, while the card is `hovered`, from the faint icons of those it lacks.
    pub fn menus(mut self, board: &Entity<Board>, hovered: bool) -> Self {
        self.board = Some(board.clone());
        self.hovered = hovered;
        self
    }

    /// Opens the priority menu of `target` from the flag, a faint one for a Task of none.
    pub fn priority_menu(mut self, target: Option<EditTarget>) -> Self {
        self.priority_target = target;
        self
    }
}

impl RenderOnce for CardFooter {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            card,
            task_id,
            assignees,
            due,
            priority,
            tags,
            board,
            priority_target,
            hovered,
        } = self;
        let row = h_flex()
            .flex_wrap()
            .items_center()
            .gap(px(GAP))
            .child(assignees);
        let Some(board) = board else {
            let flag = priority.map(|priority| {
                PriorityTrigger::new(
                    ElementId::NamedChild(Arc::new(card), "priority".into()),
                    Some(priority),
                )
            });
            return row
                .children(due)
                .children(flag)
                .when(!tags.is_empty(), |row| row.child(tag_group(tags)));
        };
        let menus = FieldMenus {
            card: Arc::new(card),
            task_id,
            board,
            hovered,
        };
        let flag = priority.map(|priority| menus.priority_flag(priority, priority_target.clone()));
        let empty_priority = priority_target.filter(|_| priority.is_none());
        let empty_fields = menus.empty_fields(due.is_none(), empty_priority, tags.is_empty());
        let due = due.map(|pill| menus.dates_menu(value_trigger(menus.part_id("due"), pill)));
        let tags = (!tags.is_empty())
            .then(|| menus.tag_menu(value_trigger(menus.part_id("tags"), tag_group(tags))));
        row.children(due)
            .children(flag)
            .children(tags)
            .children(empty_fields)
    }
}

/// What opens the menus of the Task of a card that edits.
struct FieldMenus {
    card: Arc<ElementId>,
    task_id: SharedString,
    board: Entity<Board>,
    /// Whether the card is under the pointer, which shows the fields its Task lacks.
    hovered: bool,
}

impl FieldMenus {
    /// The id of the part `name` of the foot, among those of the other cards.
    fn part_id(&self, name: &'static str) -> ElementId {
        ElementId::NamedChild(self.card.clone(), name.into())
    }

    /// The date picker, opened by `trigger`. The faint calendar and the due date share it, so
    /// that it stays put as one gives way to the other.
    fn dates_menu(&self, trigger: impl Selectable + IntoElement + 'static) -> AnyElement {
        let target = EditTarget::task(&self.board, &self.task_id);
        DatesMenu::new(self.part_id("dates-menu"), target, trigger).into_any_element()
    }

    /// The tag menu, opened by `trigger`. The faint tag and the tags share it, so that it stays
    /// open as the first tag replaces the faint one.
    fn tag_menu(&self, trigger: impl Selectable + IntoElement + 'static) -> AnyElement {
        TagMenu::new(
            self.part_id("tag-menu"),
            &self.board,
            &self.task_id,
            trigger,
        )
        .into_any_element()
    }

    /// The priority menu of `target`, opened by `trigger`. The faint flag and the flag of the
    /// priority share it, so that it stays open as one replaces the other.
    fn priority_menu(
        &self,
        target: EditTarget,
        trigger: impl Selectable + IntoElement + 'static,
    ) -> AnyElement {
        PriorityMenu::new(self.part_id("priority-menu"), target, trigger).into_any_element()
    }

    /// The flag of `priority`, which opens the priority menu of `target` when the card edits.
    fn priority_flag(&self, priority: Priority, target: Option<EditTarget>) -> AnyElement {
        let trigger = PriorityTrigger::new(self.part_id("priority"), Some(priority));
        match target {
            Some(target) => self.priority_menu(target, trigger),
            None => trigger.into_any_element(),
        }
    }

    /// The faint icon of a field the Task lacks, named `name` among the parts of the foot.
    fn empty_trigger(
        &self,
        name: &'static str,
        icon: impl Into<Icon>,
        label: &'static str,
    ) -> EmptyFieldTrigger {
        EmptyFieldTrigger::new(self.part_id(name), icon, label).revealed(self.hovered)
    }

    /// The faint icons of what the Task lacks, in the order ClickUp gives them: its due date
    /// when it has `no_due`, the priority of `priority_target`, and its tags when it has
    /// `no_tags`.
    fn empty_fields(
        &self,
        no_due: bool,
        priority_target: Option<EditTarget>,
        no_tags: bool,
    ) -> Vec<AnyElement> {
        let dates = no_due.then(|| {
            self.dates_menu(self.empty_trigger("empty-dates", IconName::Calendar, "Set due date"))
        });
        let priority = priority_target.map(|target| {
            let trigger =
                self.empty_trigger("empty-priority", PriorityFlag::Hollow, "Set priority");
            self.priority_menu(target, trigger)
        });
        let tags = no_tags
            .then(|| self.tag_menu(self.empty_trigger("empty-tags", IconName::Tag, "Add tags")));
        [dates, priority, tags].into_iter().flatten().collect()
    }
}

/// The tags as pills, wrapping when they do not fit.
fn tag_group(tags: Vec<Pill>) -> Div {
    h_flex()
        .min_w_0()
        .flex_wrap()
        .items_center()
        .gap(px(GAP))
        .children(tags)
}

/// A value of the foot that opens its menu: `content`, with room around it that the pointer
/// fills, laid over the gap so that the value stays where the foot puts it.
fn value_trigger(id: ElementId, content: impl IntoElement) -> HoverSurface {
    HoverSurface::new(id, px(RADIUS_SMALL))
        .flex()
        .min_w_0()
        .items_center()
        .p(px(VALUE_PADDING))
        .m(px(-VALUE_PADDING))
        .child(content)
}
