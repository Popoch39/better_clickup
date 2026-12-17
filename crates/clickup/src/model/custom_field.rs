//! The Custom Fields of a Task, as far as this client shows them: their name and value, read
//! only.

use std::time::SystemTime;

use super::User;

/// A field its Workspace adds to the Tasks of a List, and the value a Task holds in it.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomField {
    /// Identifier of the Custom Field in ClickUp.
    pub id: String,
    /// Name of the Custom Field.
    pub name: String,
    /// What the Task holds in the field; none while it is empty, or of a kind this client does
    /// not show.
    pub value: Option<FieldValue>,
}

/// The value of a Custom Field, by the kind of field.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    /// Text: a short or long text, an address, an email, a phone number or a place.
    Text(String),
    /// A number.
    Number(f64),
    /// An amount of money, in the currency ClickUp names, such as `EUR`.
    Money {
        /// The amount.
        amount: f64,
        /// The code of the currency; empty when ClickUp did not say.
        currency: String,
    },
    /// The options picked: one for a dropdown, any number for labels.
    Choices(Vec<FieldChoice>),
    /// A day, with its time.
    Date(SystemTime),
    /// A box ticked or not.
    Checkbox(bool),
    /// The people picked.
    People(Vec<User>),
    /// A rating: so many marks out of so many.
    Rating {
        /// How many marks are given.
        given: u32,
        /// How many marks there are.
        out_of: u32,
    },
    /// How far something is, in percent from 0 to 100.
    Progress(f64),
}

/// An option of a dropdown or of labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldChoice {
    /// Name of the option.
    pub name: String,
    /// Color of the option, as ClickUp gives it (a hex code such as `#e50000`), when it has one.
    pub color: Option<String>,
}
