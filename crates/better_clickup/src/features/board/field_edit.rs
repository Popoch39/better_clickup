//! Changing a Custom Field of a Task: what a pick, a tick or a typed text sets it to, both as the
//! board shows it and as ClickUp takes it.

use clickup::{CustomField, FieldChoice, FieldInput, FieldKind, FieldValue};

use crate::format::number_label;

/// A new value of a Custom Field of a Task, as it shows and as ClickUp takes it; both none clear
/// the field.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldChange {
    pub field_id: String,
    pub value: Option<FieldValue>,
    pub input: Option<FieldInput>,
}

/// That a typed text does not read as a value of the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotRead;

impl FieldChange {
    /// Clears `field`.
    fn clear(field: &CustomField) -> Self {
        Self::set(field, None, None)
    }

    fn set(field: &CustomField, value: Option<FieldValue>, input: Option<FieldInput>) -> Self {
        Self {
            field_id: field.id.clone(),
            value,
            input,
        }
    }

    /// Picks the option `choice_id` of a dropdown, or clears it when that option is the one
    /// picked; gives the label `choice_id`, or takes it off. None for another kind of field, or
    /// an option it does not have.
    pub fn pick(field: &CustomField, choice_id: &str) -> Option<Self> {
        let picked = picked_ids(field);
        match &field.kind {
            FieldKind::Dropdown(choices) => {
                if picked.contains(&choice_id) {
                    return Some(Self::clear(field));
                }
                let choice = choices.iter().find(|choice| choice.id == choice_id)?;
                Some(Self::set(
                    field,
                    Some(FieldValue::Choices(vec![choice.clone()])),
                    Some(FieldInput::Choice(choice.id.clone())),
                ))
            }
            FieldKind::Labels(choices) => {
                choices.iter().find(|choice| choice.id == choice_id)?;
                let kept: Vec<FieldChoice> = choices
                    .iter()
                    .filter(|choice| {
                        (choice.id == choice_id) != picked.contains(&choice.id.as_str())
                    })
                    .cloned()
                    .collect();
                if kept.is_empty() {
                    return Some(Self::clear(field));
                }
                let ids = kept.iter().map(|choice| choice.id.clone()).collect();
                Some(Self::set(
                    field,
                    Some(FieldValue::Choices(kept)),
                    Some(FieldInput::Labels(ids)),
                ))
            }
            _ => None,
        }
    }

    /// Ticks the box of `field`, or unticks it; none for another kind of field.
    pub fn toggle(field: &CustomField) -> Option<Self> {
        if field.kind != FieldKind::Checkbox {
            return None;
        }
        let ticked = !matches!(field.value, Some(FieldValue::Checkbox(true)));
        Some(Self::set(
            field,
            Some(FieldValue::Checkbox(ticked)),
            Some(FieldInput::Checkbox(ticked)),
        ))
    }

    /// What `typed` sets a text, number or money field to: nothing typed clears it. None for
    /// another kind of field.
    pub fn typed(field: &CustomField, typed: &str) -> Option<Result<Self, NotRead>> {
        let typed = typed.trim();
        if !is_typed(&field.kind) {
            return None;
        }
        if typed.is_empty() {
            return Some(Ok(Self::clear(field)));
        }
        let change = match &field.kind {
            FieldKind::Text => Ok(Self::set(
                field,
                Some(FieldValue::Text(typed.to_owned())),
                Some(FieldInput::Text(typed.to_owned())),
            )),
            FieldKind::Number => parse_number(typed).map(|number| {
                Self::set(
                    field,
                    Some(FieldValue::Number(number)),
                    Some(FieldInput::Number(number)),
                )
            }),
            FieldKind::Money { currency } => parse_number(typed).map(|amount| {
                Self::set(
                    field,
                    Some(FieldValue::Money {
                        amount,
                        currency: currency.clone(),
                    }),
                    Some(FieldInput::Number(amount)),
                )
            }),
            _ => return None,
        };
        Some(change)
    }
}

/// Whether a field of the kind `kind` is typed in: a text, a number or an amount.
pub fn is_typed(kind: &FieldKind) -> bool {
    matches!(
        kind,
        FieldKind::Text | FieldKind::Number | FieldKind::Money { .. }
    )
}

/// The ids of the options `field` has picked.
pub fn picked_ids(field: &CustomField) -> Vec<&str> {
    match &field.value {
        Some(FieldValue::Choices(choices)) => {
            choices.iter().map(|choice| choice.id.as_str()).collect()
        }
        _ => Vec::new(),
    }
}

/// The value of a typed field as its text field opens on; empty while it holds nothing.
pub fn typed_text(field: &CustomField) -> String {
    match &field.value {
        Some(FieldValue::Text(text)) => text.clone(),
        Some(FieldValue::Number(number)) => number_label(*number),
        Some(FieldValue::Money { amount, .. }) => number_label(*amount),
        _ => String::new(),
    }
}

/// A number typed with a dot or a comma before its decimals, and spaces between its thousands.
fn parse_number(typed: &str) -> Result<f64, NotRead> {
    let number: String = typed
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    number
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
        .ok_or(NotRead)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(id: &str) -> FieldChoice {
        FieldChoice {
            id: id.to_owned(),
            name: id.to_uppercase(),
            color: None,
        }
    }

    fn field(kind: FieldKind, value: Option<FieldValue>) -> CustomField {
        CustomField {
            id: "f".to_owned(),
            name: "Field".to_owned(),
            kind,
            value,
        }
    }

    /// A dropdown of "local", "staging" and "prod", at "staging".
    fn env() -> CustomField {
        field(
            FieldKind::Dropdown(vec![choice("local"), choice("staging"), choice("prod")]),
            Some(FieldValue::Choices(vec![choice("staging")])),
        )
    }

    /// Labels "a", "b" and "c", with "c" picked.
    fn areas() -> CustomField {
        field(
            FieldKind::Labels(vec![choice("a"), choice("b"), choice("c")]),
            Some(FieldValue::Choices(vec![choice("c")])),
        )
    }

    #[test]
    fn picking_another_option_of_a_dropdown_sets_it_by_its_id() {
        let change = FieldChange::pick(&env(), "prod").expect("a dropdown takes a pick");

        assert_eq!(change.input, Some(FieldInput::Choice("prod".to_owned())));
    }

    #[test]
    fn picking_the_option_a_dropdown_holds_clears_it() {
        let change = FieldChange::pick(&env(), "staging").expect("a dropdown takes a pick");

        assert_eq!((change.value, change.input), (None, None));
    }

    #[test]
    fn an_option_the_field_does_not_have_is_no_change() {
        assert_eq!(FieldChange::pick(&env(), "gone"), None);
    }

    #[test]
    fn a_label_given_joins_the_others_in_the_order_of_the_options() {
        let change = FieldChange::pick(&areas(), "a").expect("labels take a pick");

        assert_eq!(
            change.input,
            Some(FieldInput::Labels(vec!["a".to_owned(), "c".to_owned()]))
        );
    }

    #[test]
    fn taking_off_the_last_label_clears_the_field() {
        let change = FieldChange::pick(&areas(), "c").expect("labels take a pick");

        assert_eq!(change.input, None);
    }

    #[test]
    fn an_empty_checkbox_ticks() {
        let change = FieldChange::toggle(&field(FieldKind::Checkbox, None)).expect("a checkbox");

        assert_eq!(change.input, Some(FieldInput::Checkbox(true)));
    }

    #[test]
    fn a_ticked_checkbox_unticks() {
        let ticked = field(FieldKind::Checkbox, Some(FieldValue::Checkbox(true)));

        let change = FieldChange::toggle(&ticked).expect("a checkbox");

        assert_eq!(change.input, Some(FieldInput::Checkbox(false)));
    }

    #[test]
    fn text_is_set_without_the_spaces_around_it() {
        let change = FieldChange::typed(&field(FieldKind::Text, None), "  Ship it ");

        assert_eq!(
            change.map(|change| change.map(|change| change.input)),
            Some(Ok(Some(FieldInput::Text("Ship it".to_owned()))))
        );
    }

    #[test]
    fn nothing_typed_clears_the_field() {
        let notes = field(FieldKind::Text, Some(FieldValue::Text("Old".to_owned())));

        let change = FieldChange::typed(&notes, "   ");

        assert_eq!(
            change.map(|change| change.map(|change| change.value)),
            Some(Ok(None))
        );
    }

    #[test]
    fn an_amount_reads_with_a_comma_and_keeps_its_currency() {
        let budget = field(
            FieldKind::Money {
                currency: "EUR".to_owned(),
            },
            None,
        );

        let change = FieldChange::typed(&budget, "1 250,5");

        let money = FieldValue::Money {
            amount: 1250.5,
            currency: "EUR".to_owned(),
        };
        assert_eq!(
            change.map(|change| change.map(|change| change.value)),
            Some(Ok(Some(money)))
        );
    }

    #[test]
    fn a_number_field_refuses_words() {
        let change = FieldChange::typed(&field(FieldKind::Number, None), "lots");

        assert_eq!(change, Some(Err(NotRead)));
    }

    #[test]
    fn a_dropdown_is_not_typed_in() {
        assert_eq!(FieldChange::typed(&env(), "prod"), None);
    }
}
