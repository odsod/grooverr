//! What happens to each request before its method gets it (ADR-0027). The method gets a request that fits the schema.
//!
//! The order matters: names, fields that are output only, types and paths, the rules, `me` and `current`, the parent of a
//! batch, and then whose it is.

use std::sync::Arc;

use buffa_descriptor::ScalarType;
use buffa_descriptor::{FieldKind, MessageIndex, SingularKind, reflect::DynamicMessage};
use buffa_types::google::protobuf::FieldMask;
use bytes::Bytes;
use connectrpc::CodecFormat;
use grooverr_proto::v1::ErrorReason;
use serde_json::{Map, Value as Json};

use crate::server::{
    caller::Caller,
    error::{self, Error, Mistake},
    schema::{Field, Method, Schema, fits},
};

/// A request that is ready for its method.
#[derive(Debug)]
pub struct Prepared {
    /// In the same format as it came.
    pub body: Bytes,
    /// Whose things it is about: its paths, and its fields with `owner`.
    pub owners: Vec<String>,
}

/// Checks a request and brings it into one form.
///
/// # Errors
///
/// `UNKNOWN_FIELD` or `INVALID_FIELD` with all mistakes at once. `NOT_FOUND` for a `players/me` that is not there.
pub fn prepare(
    schema: &Schema,
    method: &Method,
    caller: &Caller,
    body: &Bytes,
    format: CodecFormat,
) -> Result<Prepared, Error> {
    let unreadable = |error: &dyn std::fmt::Display| {
        error::invalid_field("", &format!("It cannot be read: {error}."))
    };
    let pool = schema.pool();
    let request = match format {
        CodecFormat::Json if body.is_empty() => Json::Object(Map::new()),
        CodecFormat::Json => serde_json::from_slice(body).map_err(|error| unreadable(&error))?,
        _ => {
            let message = DynamicMessage::decode(Arc::clone(pool), method.input, body)
                .map_err(|error| unreadable(&error))?;
            to_json(&message)?
        }
    };
    let mut mistakes = Vec::new();
    let mut request = tidy(schema, method.input, request, "", &mut mistakes);
    match DynamicMessage::from_json(Arc::clone(pool), method.input, &request.to_string()) {
        Ok(message) => {
            let broken = (method.rules)(&message.encode_to_vec())?;
            // One mistake for each field is enough: the first says more.
            let broken = broken
                .into_iter()
                .filter(|rule| mistakes.iter().all(|mistake| mistake.field != rule.field));
            let broken = broken.collect::<Vec<_>>();
            mistakes.extend(broken);
        }
        Err(error) if mistakes.is_empty() => return Err(unreadable(&error)),
        // The mistakes that we found are the reason.
        Err(_) => {}
    }
    if !mistakes.is_empty() {
        return Err(error::invalid_fields(mistakes));
    }

    let mut owners = Vec::new();
    resolve(schema, method.input, &mut request, caller, &mut owners)?;
    check_parent(&request)?;
    let body = if format == CodecFormat::Json {
        request.to_string().into()
    } else {
        let message =
            DynamicMessage::from_json(Arc::clone(pool), method.input, &request.to_string());
        message
            .map_err(|error| error::internal(&error))?
            .encode_to_vec()
            .into()
    };
    Ok(Prepared { body, owners })
}

fn to_json(message: &DynamicMessage) -> Result<Json, Error> {
    let json = message.to_json().map_err(|error| error::internal(&error))?;
    serde_json::from_str(&json).map_err(|error| error::internal(&error))
}

/// Brings all names into one form, leaves out what a request cannot set, and finds unknown fields, wrong types and paths
/// with another form.
fn tidy(
    schema: &Schema,
    message: MessageIndex,
    value: Json,
    at: &str,
    mistakes: &mut Vec<Mistake>,
) -> Json {
    let (Some(fields), Json::Object(object)) = (schema.fields(message), &value) else {
        return value;
    };
    let mut tidied = Map::new();
    for (name, value) in object {
        let place = |name: &str| {
            if at.is_empty() {
                name.to_owned()
            } else {
                format!("{at}.{name}")
            }
        };
        let Some(field) = fields.get(name) else {
            let suggestion = nearest(name, fields.values().map(|field| field.name.as_str()));
            mistakes.push(Mistake {
                field: place(name),
                reason: ErrorReason::UNKNOWN_FIELD,
                description: suggestion.map_or("It has no fields.".to_owned(), |nearest| {
                    format!("There is no such field. Did you mean `{nearest}`?")
                }),
                suggestion: suggestion.map(ToOwned::to_owned),
            });
            continue;
        };
        // In JSON, `null` is the same as a field that is not there.
        if field.output_only || value.is_null() {
            continue;
        }
        let place = place(&field.name);
        if let Some(description) = wrong_value(schema, field, value) {
            mistakes.push(Mistake {
                field: place,
                reason: ErrorReason::INVALID_FIELD,
                description,
                suggestion: None,
            });
            continue;
        }
        let value = match (field.message(), value) {
            (Some(_), Json::String(mask)) if is_mask(schema, field) => mask_to_json(mask).into(),
            (Some(child), Json::Array(items)) => {
                let items = items.iter().enumerate();
                let items = items.map(|(i, item)| {
                    tidy(
                        schema,
                        child,
                        item.clone(),
                        &format!("{place}[{i}]"),
                        mistakes,
                    )
                });
                Json::Array(items.collect())
            }
            (Some(child), value) => tidy(schema, child, value.clone(), &place, mistakes),
            (None, Json::String(order)) if field.name == "order_by" => to_snake_case(order).into(),
            (None, value) => value.clone(),
        };
        tidied.insert(field.json_name.clone(), value);
    }
    Json::Object(tidied)
}

/// What is allowed in the field, if the value has another type, is no value of the enum, or has another form of path.
fn wrong_value(schema: &Schema, field: &Field, value: &Json) -> Option<String> {
    let (kind, values) = match (field.kind, value) {
        (FieldKind::Singular(kind), value) => (kind, std::slice::from_ref(value)),
        (FieldKind::List(kind), Json::Array(items)) => (kind, items.as_slice()),
        (FieldKind::List(_), _) => return Some("It must be a list, in `[ ]`.".to_owned()),
        (FieldKind::Map { .. }, _) => return None,
    };
    if values.iter().any(|value| !has_type(schema, kind, value)) {
        return Some(match kind {
            SingularKind::Scalar(ScalarType::String) => "It must be text, in quotes.".to_owned(),
            SingularKind::Scalar(ScalarType::Bool) => "It must be `true` or `false`.".to_owned(),
            SingularKind::Scalar(ScalarType::Bytes) => "It must be bytes in base64.".to_owned(),
            SingularKind::Scalar(_) => "It must be a number.".to_owned(),
            SingularKind::Enum(index) => {
                // The first value is never used.
                let names = schema.pool().enumeration(index).values().iter().skip(1);
                let names = names
                    .map(|value| format!("`{}`", value.name()))
                    .collect::<Vec<_>>();
                format!("It must be one of {}.", names.join(", "))
            }
            SingularKind::Message(index) if schema.fields(index).is_some() => {
                "It must be an object, in `{ }`.".to_owned()
            }
            SingularKind::Message(index) if is_time(schema, index) => {
                "It must be a time, such as `2026-12-01T00:00:00Z`.".to_owned()
            }
            SingularKind::Message(_) => "It must be text, such as `display_name,role`.".to_owned(),
        });
    }
    let fits_none = |path: &str| !field.patterns.iter().any(|pattern| fits(path, pattern));
    if !field.patterns.is_empty() && values.iter().filter_map(Json::as_str).any(fits_none) {
        return Some(format!(
            "It must be a path such as `{}`.",
            field.patterns.join("` or `")
        ));
    }
    None
}

fn has_type(schema: &Schema, kind: SingularKind, value: &Json) -> bool {
    match kind {
        SingularKind::Scalar(ScalarType::String | ScalarType::Bytes) => value.is_string(),
        SingularKind::Scalar(ScalarType::Bool) => value.is_boolean(),
        // Protobuf allows a number in quotes, because JavaScript has no large ones.
        SingularKind::Scalar(_) => {
            value.is_number()
                || value
                    .as_str()
                    .is_some_and(|text| text.parse::<f64>().is_ok())
        }
        SingularKind::Enum(index) => {
            let value = value.as_str();
            value.is_some_and(|name| {
                schema
                    .pool()
                    .enumeration(index)
                    .value_by_name(name)
                    .is_some()
            })
        }
        SingularKind::Message(index) if schema.fields(index).is_some() => value.is_object(),
        SingularKind::Message(index) if is_time(schema, index) => value
            .as_str()
            .is_some_and(|time| time.parse::<jiff::Timestamp>().is_ok()),
        SingularKind::Message(_) => value.is_string(),
    }
}

fn is_time(schema: &Schema, message: MessageIndex) -> bool {
    schema.pool().message(message).full_name() == "google.protobuf.Timestamp"
}

fn is_mask(schema: &Schema, field: &Field) -> bool {
    use buffa::MessageName;
    field
        .message()
        .is_some_and(|index| schema.pool().message(index).full_name() == FieldMask::FULL_NAME)
}

/// Turns `me` and `current` into real paths, and collects whose things the request is about.
fn resolve(
    schema: &Schema,
    message: MessageIndex,
    value: &mut Json,
    caller: &Caller,
    owners: &mut Vec<String>,
) -> Result<(), Error> {
    let (Some(fields), Json::Object(object)) = (schema.fields(message), value) else {
        return Ok(());
    };
    for (name, value) in object {
        let field = &fields[name];
        let items = match value {
            Json::Array(items) => items.as_mut_slice(),
            value => std::slice::from_mut(value),
        };
        for item in items {
            if let Some(child) = field.message() {
                resolve(schema, child, item, caller, owners)?;
            }
            let Json::String(path) = item else { continue };
            if field.patterns.is_empty() {
                continue;
            }
            *path = caller.resolve(path)?;
            if field.owner {
                owners.push(path.clone());
            }
        }
    }
    Ok(())
}

/// Each of the `paths` of a batch must be below its `parent`. The rules of the schema cannot say that of `players/me`.
fn check_parent(request: &Json) -> Result<(), Error> {
    let (Some(parent), Some(paths)) = (request["parent"].as_str(), request["paths"].as_array())
    else {
        return Ok(());
    };
    let is_below = |path: &Json| {
        let rest = path.as_str().and_then(|path| path.strip_prefix(parent));
        rest.is_some_and(|rest| rest.starts_with('/'))
    };
    if paths.iter().all(is_below) {
        return Ok(());
    }
    let why = format!("Each path must be of the `parent`, which is `{parent}`.");
    Err(error::invalid_field("paths", &why))
}

/// The JSON of a mask has only `displayName`, but we take both.
fn mask_to_json(mask: &str) -> String {
    let mut json = String::new();
    let mut after_underscore = false;
    for character in mask.chars().filter(|character| !character.is_whitespace()) {
        if character == '_' {
            after_underscore = true;
        } else if std::mem::take(&mut after_underscore) {
            json.extend(character.to_uppercase());
        } else {
            json.push(character);
        }
    }
    json
}

/// `displayName` becomes `display_name`.
#[must_use]
pub fn to_snake_case(names: &str) -> String {
    let mut snake = String::new();
    for character in names.chars() {
        if character.is_ascii_uppercase() {
            snake.push('_');
        }
        snake.push(character.to_ascii_lowercase());
    }
    snake
}

/// The name that needs the fewest changes to become `name`, without case.
pub fn nearest<'a>(name: &str, names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let name = name.to_ascii_lowercase();
    // With the name too, so that it is the same each time.
    names.min_by_key(|other| (distance(&name, &other.to_ascii_lowercase()), *other))
}

/// How many letters must be added, removed or changed (Levenshtein).
fn distance(from: &str, to: &str) -> usize {
    let to = to.chars().collect::<Vec<_>>();
    let mut row = (0..=to.len()).collect::<Vec<_>>();
    for (i, letter) in from.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for j in 0..to.len() {
            let changed = diagonal + usize::from(letter != to[j]);
            diagonal = row[j + 1];
            row[j + 1] = changed.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[to.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_name_is_found() {
        let names = ["filter", "order_by", "parent", "page_token"];
        assert_eq!(nearest("filtr", names.into_iter()), Some("filter"));
        assert_eq!(nearest("orderby", names.into_iter()), Some("order_by"));
        assert_eq!(nearest("pageTokn", names.into_iter()), Some("page_token"));
        assert_eq!(
            nearest("listsong", names.into_iter().chain(["ListSongs"])),
            Some("ListSongs")
        );
    }

    #[test]
    fn both_forms_of_names_are_one() {
        assert_eq!(mask_to_json("display_name, role"), "displayName,role");
        assert_eq!(mask_to_json("displayName"), "displayName");
        assert_eq!(to_snake_case("-createTime, random"), "-create_time, random");
    }
}
