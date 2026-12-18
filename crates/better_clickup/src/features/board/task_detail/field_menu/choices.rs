//! Which options of a dropdown or of labels the menu lists for a query: all of them, in their
//! order, each kept when the query is part of its name, those the Task holds marked picked.

use clickup::{CustomField, FieldChoice, FieldKind};
use gpui_kit::SharedString;

use crate::features::board::field_edit::picked_ids;

/// An option the menu lists, and whether the Task holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownChoice {
    pub choice: FieldChoice,
    pub picked: bool,
}

/// The options the menu lists, as of the last change of the field or of the query.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShownChoices {
    choices: Vec<ShownChoice>,
    query: SharedString,
}

impl ShownChoices {
    /// The options of `field` whose name holds `query`, whatever its case and the spaces around
    /// it; none for a field that is no dropdown nor labels, or that the Task no longer has.
    pub fn of(field: Option<&CustomField>, query: &str) -> Self {
        let query = query.trim();
        let needle = query.to_lowercase();
        let choices = field
            .map(|field| {
                let options: &[FieldChoice] = match &field.kind {
                    FieldKind::Dropdown(options) | FieldKind::Labels(options) => options,
                    _ => &[],
                };
                let picked = picked_ids(field);
                options
                    .iter()
                    .filter(|choice| {
                        needle.is_empty() || choice.name.to_lowercase().contains(&needle)
                    })
                    .map(|choice| ShownChoice {
                        picked: picked.contains(&choice.id.as_str()),
                        choice: choice.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            choices,
            query: query.to_owned().into(),
        }
    }

    pub fn choices(&self) -> &[ShownChoice] {
        &self.choices
    }

    pub fn query(&self) -> &SharedString {
        &self.query
    }

    pub fn len(&self) -> usize {
        self.choices.len()
    }

    pub fn get(&self, index: usize) -> Option<&ShownChoice> {
        self.choices.get(index)
    }

    /// Where the first option the Task holds is listed, if one is.
    pub fn first_picked(&self) -> Option<usize> {
        self.choices.iter().position(|shown| shown.picked)
    }
}

#[cfg(test)]
mod tests {
    use clickup::FieldValue;

    use super::*;

    fn choice(id: &str, name: &str) -> FieldChoice {
        FieldChoice {
            id: id.to_owned(),
            name: name.to_owned(),
            color: None,
        }
    }

    /// A dropdown of "LOCAL", "STAGING" and "PROD", at "STAGING".
    fn env() -> CustomField {
        CustomField {
            id: "env".to_owned(),
            name: "Env.".to_owned(),
            kind: FieldKind::Dropdown(vec![
                choice("l", "LOCAL"),
                choice("s", "STAGING"),
                choice("p", "PROD"),
            ]),
            value: Some(FieldValue::Choices(vec![choice("s", "STAGING")])),
        }
    }

    fn names(shown: &ShownChoices) -> Vec<&str> {
        shown
            .choices()
            .iter()
            .map(|shown| shown.choice.name.as_str())
            .collect()
    }

    #[test]
    fn lists_every_option_in_its_order_the_one_held_marked() {
        let shown = ShownChoices::of(Some(&env()), "");

        assert_eq!(
            (names(&shown), shown.first_picked()),
            (vec!["LOCAL", "STAGING", "PROD"], Some(1))
        );
    }

    #[test]
    fn a_query_keeps_the_options_whose_name_holds_it_whatever_its_case() {
        let shown = ShownChoices::of(Some(&env()), " pro ");

        assert_eq!(names(&shown), ["PROD"]);
    }

    #[test]
    fn a_field_the_task_no_longer_has_lists_nothing() {
        assert_eq!(ShownChoices::of(None, "").len(), 0);
    }
}
