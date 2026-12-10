//! A tag of a Task, as a neutral pill.

use crate::components::Pill;

pub fn tag_pill(name: &str) -> Pill {
    Pill::new(format!("#{name}"))
}
