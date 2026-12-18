//! The assignee menu of a Task, as ClickUp has it: opened from the assignee chip of the drawer and
//! the sheet, the avatars of a card or those of a List row. A field narrows the people down, the
//! assignees of the Task listed first; a click or Enter assigns a person, or unassigns them, and
//! the menu stays open for the next one.

mod keys;
mod menu;
mod panel;
mod people;
mod rows;
mod trigger;

pub use keys::bind_assignee_menu_keys;
pub use menu::AssigneeMenu;
pub(super) use people::MembersState;
pub use trigger::AssigneeTrigger;

#[cfg(test)]
pub use rows::PEOPLE_SELECTOR;
