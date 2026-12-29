//! The types that a page needs, as TypeScript.

use std::{
    collections::{HashSet, VecDeque},
    fmt::Write as _,
};

use buffa_descriptor::{
    EnumIndex, FieldDescriptor, FieldKind, MessageIndex, ScalarType, SingularKind,
};

use super::{Doc, DocsError, format_comment, rules};
use crate::server::schema::{Schema, TypeId};

/// More values than this are only shown on the page of the enum.
const INLINE_ENUM_VALUES: usize = 10;
/// The most characters in a line of the values of a short enum.
const VALUE_LINE_LENGTH: usize = 120;

/// The TypeScript of all types that `roots` reach, each once.
///
/// # Errors
///
/// If a comment is missing or a rule is unknown.
pub(crate) fn render(doc: &Doc<'_>, roots: &[TypeId]) -> Result<String, DocsError> {
    let ids = reachable(doc.schema, roots);
    let mut aliases = Aliases::default();
    let mut types = Vec::new();
    for id in ids {
        match id {
            TypeId::Message(index) => types.push(message(doc, index, &mut aliases)?),
            TypeId::Enum(index) => types.push(enumeration(doc, index, roots.contains(&id))?),
        }
    }
    let mut out = String::new();
    for (name, patterns) in aliases.0 {
        let patterns = patterns
            .iter()
            .map(|pattern| format!("`{pattern}`"))
            .collect::<Vec<_>>()
            .join(" or ");
        writeln!(out, "/** {patterns} */\ntype {name} = string;").expect("a String takes all");
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(&types.join("\n"));
    Ok(out)
}

/// The types that `roots` reach, in the order that they are found.
fn reachable(schema: &Schema, roots: &[TypeId]) -> Vec<TypeId> {
    let mut queue = VecDeque::from(roots.to_vec());
    let mut seen = HashSet::new();
    let mut order = Vec::new();
    while let Some(id) = queue.pop_front() {
        if !seen.insert(id) {
            continue;
        }
        order.push(id);
        let TypeId::Message(index) = id else {
            continue;
        };
        for field in schema.pool().message(index).fields() {
            let kind = match field.kind() {
                FieldKind::Singular(kind) | FieldKind::List(kind) => kind,
                FieldKind::Map { .. } => continue,
            };
            match kind {
                SingularKind::Message(index)
                    if schema
                        .pool()
                        .message(index)
                        .full_name()
                        .starts_with("grooverr.v1.") =>
                {
                    queue.push_back(TypeId::Message(index));
                }
                SingularKind::Enum(index)
                    if schema
                        .pool()
                        .enumeration(index)
                        .full_name()
                        .starts_with("grooverr.v1.") =>
                {
                    queue.push_back(TypeId::Enum(index));
                }
                _ => {}
            }
        }
    }
    order
}

#[derive(Default)]
struct Aliases(Vec<(String, Vec<String>)>, HashSet<String>);

impl Aliases {
    fn add(&mut self, name: String, patterns: Vec<String>) {
        if self.1.insert(name.clone()) {
            self.0.push((name, patterns));
        }
    }
}

fn name(doc: &Doc<'_>, id: TypeId) -> Result<String, DocsError> {
    doc.schema
        .type_id_name(id)
        .ok_or_else(|| DocsError::render("a type is not in the API"))
}

fn message(doc: &Doc<'_>, index: MessageIndex, aliases: &mut Aliases) -> Result<String, DocsError> {
    let message = doc.schema.pool().message(index);
    let comment = doc.text(message.full_name())?;
    let message_rules = rules::message(doc, message)?;
    let header = format_comment(&comment, &message_rules, "");
    let name = name(doc, TypeId::Message(index))?;

    let mut rest = Vec::new();
    let mut groups: Vec<(u16, Vec<&FieldDescriptor>)> = Vec::new();
    for field in message.fields() {
        let index = field
            .oneof_index()
            .filter(|index| !message.oneofs()[usize::from(*index)].is_synthetic());
        if let Some(index) = index {
            if let Some((_, fields)) = groups.iter_mut().find(|(i, _)| *i == index) {
                fields.push(field);
            } else {
                groups.push((index, vec![field]));
            }
        } else {
            rest.push(field);
        }
    }

    let mut rest_text = String::new();
    for field in rest {
        rest_text.push_str(&render_field(
            doc, index, message, field, "  ", false, aliases,
        )?);
    }
    if groups.is_empty() {
        return Ok(format!("{header}interface {name} {{\n{rest_text}}}\n"));
    }
    let mut union = String::new();
    for (_, fields) in groups {
        for field in fields {
            union.push_str("  | {\n");
            union.push_str(&render_field(
                doc, index, message, field, "      ", true, aliases,
            )?);
            union.push_str("    }\n");
        }
    }
    if rest_text.is_empty() {
        Ok(format!(
            "{header}type {name} =\n{};\n",
            union.trim_end_matches('\n')
        ))
    } else {
        Ok(format!(
            "{header}type {name} = {{\n{rest_text}}} & (\n{union});\n"
        ))
    }
}

fn render_field(
    doc: &Doc<'_>,
    message_index: MessageIndex,
    message: &buffa_descriptor::MessageDescriptor,
    field: &FieldDescriptor,
    indent: &str,
    in_oneof: bool,
    aliases: &mut Aliases,
) -> Result<String, DocsError> {
    let comment = doc.text(&format!("{}.{}", message.full_name(), field.name()))?;
    let field_rules = rules::field(doc, field)?;
    let comment = format_comment(&comment, &field_rules.sentences, indent);
    let fields = doc
        .schema
        .fields(message_index)
        .ok_or_else(|| DocsError::render(format!("{} has no fields", message.full_name())))?;
    let schema_field = fields
        .get(field.name())
        .ok_or_else(|| DocsError::render(format!("no field {}", field.name())))?;
    let readonly = if schema_field.output_only {
        "readonly "
    } else {
        ""
    };
    let optional = if in_oneof || field_rules.required {
        ""
    } else {
        "?"
    };
    let kind = field_type(
        doc,
        message_index,
        message,
        field,
        &schema_field.patterns,
        field_rules.values.as_deref(),
        aliases,
    )?;
    Ok(format!(
        "{comment}{indent}{readonly}{}{optional}: {kind};\n",
        field.json_name()
    ))
}

fn field_type(
    doc: &Doc<'_>,
    message_index: MessageIndex,
    message: &buffa_descriptor::MessageDescriptor,
    field: &FieldDescriptor,
    patterns: &[String],
    values: Option<&[i32]>,
    aliases: &mut Aliases,
) -> Result<String, DocsError> {
    if field.name() == "path"
        && let Some(patterns) = doc.schema.resource_patterns(message_index)
    {
        let alias = format!("{}Path", name(doc, TypeId::Message(message_index))?);
        aliases.add(alias.clone(), patterns.to_vec());
        return Ok(alias);
    }
    if !patterns.is_empty() {
        if let Some(alias) = doc.schema.path_name(patterns) {
            aliases.add(alias.clone(), patterns.to_vec());
            return Ok(list(field, alias));
        }
        return Ok(list(field, "string".to_owned()));
    }
    let kind = match field.kind() {
        FieldKind::Singular(kind) | FieldKind::List(kind) => singular(doc, kind, values)?,
        FieldKind::Map { .. } => {
            return Err(DocsError::render(format!(
                "{} uses a map, which the renderer does not know",
                message.full_name()
            )));
        }
    };
    Ok(list(field, kind))
}

fn list(field: &FieldDescriptor, kind: String) -> String {
    if let FieldKind::List(_) = field.kind() {
        if kind.contains('|') {
            format!("({kind})[]")
        } else {
            format!("{kind}[]")
        }
    } else {
        kind
    }
}

fn singular(
    doc: &Doc<'_>,
    kind: SingularKind,
    values: Option<&[i32]>,
) -> Result<String, DocsError> {
    if let Some(values) = values {
        return Ok(values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" | "));
    }
    Ok(match kind {
        SingularKind::Scalar(ScalarType::Bool) => "boolean".to_owned(),
        SingularKind::Scalar(
            ScalarType::String
            | ScalarType::Bytes
            | ScalarType::Int64
            | ScalarType::Uint64
            | ScalarType::Sint64
            | ScalarType::Fixed64
            | ScalarType::Sfixed64,
        ) => "string".to_owned(),
        SingularKind::Scalar(_) => "number".to_owned(),
        SingularKind::Enum(index) => name(doc, TypeId::Enum(index))?,
        SingularKind::Message(index) => {
            let full_name = doc.schema.pool().message(index).full_name();
            match full_name {
                "google.protobuf.Timestamp" | "google.protobuf.FieldMask" => "string".to_owned(),
                "google.protobuf.Empty" => {
                    return Err(DocsError::render("a field has the type Empty"));
                }
                _ => name(doc, TypeId::Message(index))?,
            }
        }
    })
}

fn enumeration(doc: &Doc<'_>, index: EnumIndex, full: bool) -> Result<String, DocsError> {
    let enumeration = doc.schema.pool().enumeration(index);
    let name = name(doc, TypeId::Enum(index))?;
    let comment = doc.text(enumeration.full_name())?;
    let values = enumeration.values().iter().skip(1).collect::<Vec<_>>();
    if full || values.len() <= INLINE_ENUM_VALUES {
        let header = format_comment(&comment, &[], "");
        let mut entries = Vec::new();
        for value in values {
            let comment = doc.text(&format!("{}.{}", enumeration.full_name(), value.name()))?;
            let comment = format_comment(&comment, &[], "  ");
            entries.push(format!("{comment}  | \"{}\"", value.name()));
        }
        return Ok(format!("{header}type {name} =\n{};\n", entries.join("\n")));
    }
    let link = format!("What each means: /docs/{name}.");
    let header = format_comment(&comment, &[link], "");
    let lines = value_lines(values.iter().map(|value| value.name()));
    Ok(format!("{header}type {name} =\n{lines};\n"))
}

/// The values of an enum on lines of at most [`VALUE_LINE_LENGTH`] characters.
fn value_lines<'a>(values: impl Iterator<Item = &'a str>) -> String {
    let mut lines = Vec::new();
    let mut line = String::from("  |");
    for value in values {
        let item = format!("\"{value}\"");
        let sep = if line.len() == 3 { " " } else { " | " };
        if line.len() > 3 && line.len() + sep.len() + item.len() > VALUE_LINE_LENGTH {
            lines.push(line);
            line = format!("  | {item}");
        } else {
            line.push_str(sep);
            line.push_str(&item);
        }
    }
    lines.push(line);
    lines.join("\n")
}

/// The methods of the API that use `target`, directly or through another type.
pub(crate) fn used_by(schema: &Schema, target: TypeId) -> Vec<String> {
    let mut used = Vec::new();
    for method in schema.methods().into_values() {
        let roots = [
            TypeId::Message(method.input),
            TypeId::Message(method.output),
        ];
        if reachable(schema, &roots).contains(&target) {
            used.push(method.name.clone());
        }
    }
    used.sort();
    used.dedup();
    used
}
