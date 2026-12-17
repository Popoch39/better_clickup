//! The Custom Fields of a Task. Their value takes a shape of its own for each kind of field, and
//! ClickUp sends some as numbers in one place and as strings in another, so each field is read
//! from loose JSON: a field that does not read is left out rather than failing the whole Task.

use std::time::{Duration, SystemTime};

use serde::Deserialize;
use serde_json::{Value, json};

use super::LooseNumber;
use super::user::WireUser;
use crate::model::{CustomField, FieldChoice, FieldInput, FieldKind, FieldValue, User};

/// The rating ClickUp gives out of, when the field does not say.
const DEFAULT_RATING_COUNT: u32 = 5;

/// A Custom Field as a Task lists it.
#[derive(Deserialize)]
struct WireCustomField {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    type_config: Value,
    #[serde(default)]
    value: Value,
}

/// An option of a dropdown, named `name`, or of labels, named `label`.
#[derive(Deserialize)]
struct WireOption {
    id: Option<String>,
    name: Option<String>,
    label: Option<String>,
    color: Option<String>,
    orderindex: Option<LooseNumber>,
}

impl WireOption {
    fn into_choice(self) -> Option<FieldChoice> {
        Some(FieldChoice {
            id: self.id?,
            name: self.name.or(self.label)?,
            color: self.color.filter(|color| !color.is_empty()),
        })
    }
}

/// The Custom Fields of a Task, those that read, in their order.
pub(super) fn custom_fields(fields: Vec<Value>) -> Vec<CustomField> {
    fields
        .into_iter()
        .filter_map(|field| serde_json::from_value::<WireCustomField>(field).ok())
        .map(|field| CustomField {
            value: field_value(&field.kind, &field.value, &field.type_config),
            kind: field_kind(&field.kind, &field.type_config),
            id: field.id,
            name: field.name,
        })
        .collect()
}

/// The body that sets a Custom Field to `input`.
pub(crate) fn set_field_request(input: &FieldInput) -> Value {
    let value = match input {
        FieldInput::Text(text) => json!(text),
        FieldInput::Number(number) => json!(number),
        FieldInput::Choice(id) => json!(id),
        FieldInput::Labels(ids) => json!(ids),
        FieldInput::Checkbox(ticked) => json!(ticked),
    };
    json!({ "value": value })
}

/// The kind of a field ClickUp names `kind`, set up as `config` says.
fn field_kind(kind: &str, config: &Value) -> FieldKind {
    match kind {
        "short_text" | "text" | "url" | "email" | "phone" => FieldKind::Text,
        "number" => FieldKind::Number,
        "currency" => FieldKind::Money {
            currency: config_text(config, "currency_type").unwrap_or_default(),
        },
        "drop_down" => FieldKind::Dropdown(choices(config)),
        "labels" => FieldKind::Labels(choices(config)),
        "checkbox" => FieldKind::Checkbox,
        _ => FieldKind::ReadOnly,
    }
}

/// The options `config` lists, those that read, in their order.
fn choices(config: &Value) -> Vec<FieldChoice> {
    options(config)
        .into_iter()
        .filter_map(WireOption::into_choice)
        .collect()
}

/// What `value` holds for a field of the kind `kind`, set up as `config` says; none when it is
/// empty or does not read.
fn field_value(kind: &str, value: &Value, config: &Value) -> Option<FieldValue> {
    if value.is_null() {
        return None;
    }
    match kind {
        "short_text" | "text" | "url" | "email" | "phone" => text(value).map(FieldValue::Text),
        "number" => number(value).map(FieldValue::Number),
        "currency" => number(value).map(|amount| FieldValue::Money {
            amount,
            currency: config_text(config, "currency_type").unwrap_or_default(),
        }),
        "drop_down" => {
            dropdown_choice(value, config).map(|choice| FieldValue::Choices(vec![choice]))
        }
        "labels" => non_empty(label_choices(value, config)).map(FieldValue::Choices),
        "date" => number(value).and_then(instant).map(FieldValue::Date),
        "checkbox" => checkbox(value).map(FieldValue::Checkbox),
        "users" => non_empty(people(value)).map(FieldValue::People),
        "emoji" => rating(value, config),
        "manual_progress" | "automatic_progress" => value
            .get("percent_completed")
            .and_then(number)
            .map(FieldValue::Progress),
        "location" => value
            .get("formatted_address")
            .and_then(text)
            .map(FieldValue::Text),
        "tasks" => task_names(value).map(FieldValue::Text),
        // A formula, or a kind this client does not know: shown when it reads as a number or text.
        _ => number(value)
            .map(FieldValue::Number)
            .or_else(|| text(value).map(FieldValue::Text)),
    }
}

/// `value` as text, unless it is not text or is blank.
fn text(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// `value` as a number, whether ClickUp sent a number or a string holding one.
fn number(value: &Value) -> Option<f64> {
    serde_json::from_value::<LooseNumber>(value.clone())
        .ok()?
        .value()
}

/// The instant `millis` milliseconds after the Unix epoch.
fn instant(millis: f64) -> Option<SystemTime> {
    let since = Duration::try_from_secs_f64(millis / 1000.).ok()?;
    SystemTime::UNIX_EPOCH.checked_add(since)
}

/// The text `config` holds under `key`.
fn config_text(config: &Value, key: &str) -> Option<String> {
    config.get(key).and_then(text)
}

/// The options `config` lists.
fn options(config: &Value) -> Vec<WireOption> {
    config
        .get("options")
        .and_then(|options| serde_json::from_value(options.clone()).ok())
        .unwrap_or_default()
}

/// The option of a dropdown `value` names: by its place in the order of the options, as ClickUp
/// sends it on a Task, or by its id.
fn dropdown_choice(value: &Value, config: &Value) -> Option<FieldChoice> {
    let place = number(value);
    let id = value.as_str();
    options(config)
        .into_iter()
        .find(|option| {
            let at_place =
                place.is_some() && option.orderindex.as_ref().and_then(LooseNumber::value) == place;
            at_place || (id.is_some() && option.id.as_deref() == id)
        })
        .and_then(WireOption::into_choice)
}

/// The labels `value` names by their ids, in the order of the options.
fn label_choices(value: &Value, config: &Value) -> Vec<FieldChoice> {
    let Some(ids) = value.as_array() else {
        return Vec::new();
    };
    let picked = |option: &WireOption| {
        option
            .id
            .as_deref()
            .is_some_and(|id| ids.iter().any(|picked| picked.as_str() == Some(id)))
    };
    options(config)
        .into_iter()
        .filter(picked)
        .filter_map(WireOption::into_choice)
        .collect()
}

/// Whether the box is ticked, sent as a boolean or as `"true"` or `"false"`.
fn checkbox(value: &Value) -> Option<bool> {
    value
        .as_bool()
        .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
}

/// The people `value` lists, those that read.
fn people(value: &Value) -> Vec<User> {
    value
        .as_array()
        .map(|users| {
            users
                .iter()
                .filter_map(|user| serde_json::from_value::<WireUser>(user.clone()).ok())
                .map(User::from)
                .collect()
        })
        .unwrap_or_default()
}

/// How many marks a rating gives, out of how many its field has.
fn rating(value: &Value, config: &Value) -> Option<FieldValue> {
    let marks = |number: f64| (number >= 0.).then(|| number.round()).map(|n| n as u32);
    let given = number(value).and_then(marks)?;
    let out_of = config
        .get("count")
        .and_then(number)
        .and_then(marks)
        .unwrap_or(DEFAULT_RATING_COUNT);
    Some(FieldValue::Rating { given, out_of })
}

/// The names of the Tasks a relationship field lists, one after the other.
fn task_names(value: &Value) -> Option<String> {
    let names: Vec<&str> = value
        .as_array()?
        .iter()
        .filter_map(|task| task.get("name")?.as_str())
        .collect();
    (!names.is_empty()).then(|| names.join(", "))
}

/// `items`, unless there are none.
fn non_empty<T>(items: Vec<T>) -> Option<Vec<T>> {
    (!items.is_empty()).then_some(items)
}
