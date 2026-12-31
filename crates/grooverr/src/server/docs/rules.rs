//! A rule of the schema in words.

use std::fmt::Display;

use buffa::ExtensionSet;
use buffa_descriptor::{FieldDescriptor, MessageDescriptor};
use protovalidate_buffa::proto::{
    self,
    __buffa::oneof::{double_rules, int32rules, int64rules},
    field_rules::Type as Rule,
};

use super::{Doc, DocsError};

/// What a field's rules say.
#[derive(Debug, Default)]
pub struct FieldDocs {
    /// If the field must be set.
    pub required: bool,
    /// The values of an `int32` that it can have.
    pub values: Option<Vec<i32>>,
    /// The rules in words.
    pub sentences: Vec<String>,
}

/// The rules of a field.
///
/// # Errors
///
/// If the schema has a rule that the renderer does not know.
pub fn field(doc: &Doc<'_>, field: &FieldDescriptor) -> Result<FieldDocs, DocsError> {
    let Some(options) = field.options() else {
        return Ok(FieldDocs::default());
    };
    let Some(rules) = options.extension(&proto::FIELD) else {
        return Ok(FieldDocs::default());
    };
    field_rules(doc, &rules, field.name())
}

fn field_rules(
    doc: &Doc<'_>,
    rules: &proto::FieldRules,
    name: &str,
) -> Result<FieldDocs, DocsError> {
    if !rules.cel_expression.is_empty()
        || rules.ignore.is_some()
        || !rules.__buffa_unknown_fields.is_empty()
    {
        return Err(unknown(name, "field"));
    }
    let mut docs = FieldDocs {
        required: rules.required == Some(true),
        ..FieldDocs::default()
    };
    for rule in &rules.cel {
        docs.sentences.push(rule_text(doc, rule, name)?);
    }
    match &rules.r#type {
        None => {}
        Some(Rule::String(rules)) => string(doc, &mut docs, rules, name)?,
        Some(Rule::Bytes(rules)) => bytes(&mut docs, rules, name)?,
        Some(Rule::Int32(rules)) => int32(&mut docs, rules, name)?,
        Some(Rule::Int64(rules)) => int64(&mut docs, rules, name)?,
        Some(Rule::Double(rules)) => double(&mut docs, rules, name)?,
        Some(Rule::Repeated(rules)) => repeated(doc, &mut docs, rules, name)?,
        Some(Rule::FieldMask(rules)) => field_mask(doc, &mut docs, rules, name)?,
        Some(Rule::Enum(rules)) => enumeration(doc, &mut docs, rules, name)?,
        Some(_) => return Err(unknown(name, "field type")),
    }
    Ok(docs)
}

/// The rules of a message.
///
/// # Errors
///
/// If the schema has a rule that the renderer does not know.
pub fn message(doc: &Doc<'_>, message: &MessageDescriptor) -> Result<Vec<String>, DocsError> {
    let Some(options) = message.options() else {
        return Ok(Vec::new());
    };
    let Some(rules) = options.extension(&proto::MESSAGE) else {
        return Ok(Vec::new());
    };
    if !rules.cel_expression.is_empty()
        || !rules.oneof.is_empty()
        || !rules.__buffa_unknown_fields.is_empty()
    {
        return Err(unknown(message.full_name(), "message"));
    }
    let name = message.full_name();
    rules
        .cel
        .iter()
        .map(|rule| rule_text(doc, rule, name))
        .collect()
}

fn rule_text(doc: &Doc<'_>, rule: &proto::Rule, place: &str) -> Result<String, DocsError> {
    let text = rule
        .message
        .as_deref()
        .ok_or_else(|| unknown(place, "CEL rule without a message"))?;
    Ok(sentence(doc, text))
}

fn sentence(doc: &Doc<'_>, text: &str) -> String {
    let text = doc.rewrite(text.trim());
    let mut chars = text.chars();
    let mut out = String::new();
    if let Some(first) = chars.next() {
        out.extend(first.to_uppercase());
        out.push_str(chars.as_str());
    }
    if !out.ends_with('.') {
        out.push('.');
    }
    out
}

fn unknown(place: &str, rule: &str) -> DocsError {
    DocsError::render(format!("unknown rule ({rule}) at `{place}`"))
}

fn bytes(out: &mut FieldDocs, rules: &proto::BytesRules, field: &str) -> Result<(), DocsError> {
    let known = proto::BytesRules {
        max_len: rules.max_len,
        ..proto::BytesRules::default()
    };
    if *rules != known {
        return Err(unknown(field, "bytes"));
    }
    if let Some(most) = rules.max_len {
        out.sentences.push(format!("At most {most} bytes."));
    }
    Ok(())
}

fn string(
    doc: &Doc<'_>,
    out: &mut FieldDocs,
    rules: &proto::StringRules,
    field: &str,
) -> Result<(), DocsError> {
    if rules.r#const.is_some()
        || rules.len.is_some()
        || rules.max_len.is_some()
        || rules.len_bytes.is_some()
        || rules.min_bytes.is_some()
        || rules.max_bytes.is_some()
        || rules.suffix.is_some()
        || rules.contains.is_some()
        || !rules.r#in.is_empty()
        || rules.strict.is_some()
        || !rules.example.is_empty()
        || rules.well_known.is_some()
    {
        return Err(unknown(field, "string"));
    }
    if let Some(n) = rules.min_len {
        match n {
            0 => {}
            1 => out.sentences.push("Not empty.".to_owned()),
            n => out.sentences.push(format!("At least {n} characters.")),
        }
    }
    if let Some(pattern) = &rules.pattern {
        out.sentences.push(format!("Matches /{pattern}/."));
    }
    if let Some(prefix) = &rules.prefix {
        out.sentences.push(format!("Starts with \"{prefix}\"."));
    }
    if let Some(text) = &rules.not_contains {
        out.sentences.push(format!("Must not contain \"{text}\"."));
    }
    if !rules.not_in.is_empty() {
        let values = rules
            .not_in
            .iter()
            .map(|value| format!("\"{value}\""))
            .collect::<Vec<_>>()
            .join(" or ");
        out.sentences.push(format!("Must not be {values}."));
    }
    for field_rule in &rules.__buffa_unknown_fields.0 {
        let text = doc
            .schema
            .predefined_rule("buf.validate.StringRules", field_rule.number)
            .ok_or_else(|| unknown(field, "string extension"))?;
        out.sentences.push(sentence(doc, text));
    }
    Ok(())
}

fn int32(out: &mut FieldDocs, rules: &proto::Int32Rules, field: &str) -> Result<(), DocsError> {
    if rules.r#const.is_some()
        || !rules.not_in.is_empty()
        || !rules.example.is_empty()
        || !rules.__buffa_unknown_fields.is_empty()
    {
        return Err(unknown(field, "int32"));
    }
    if !rules.r#in.is_empty() {
        out.values = Some(rules.r#in.clone());
    }
    let (mut gte, mut lte, mut gt, mut lt) = (None, None, None, None);
    match rules.greater_than.as_ref() {
        Some(int32rules::GreaterThan::Gt(value)) => gt = Some(*value),
        Some(int32rules::GreaterThan::Gte(value)) => gte = Some(*value),
        None => {}
    }
    match rules.less_than.as_ref() {
        Some(int32rules::LessThan::Lt(value)) => lt = Some(*value),
        Some(int32rules::LessThan::Lte(value)) => lte = Some(*value),
        None => {}
    }
    bounds(gte, lte, gt, lt, &mut out.sentences);
    Ok(())
}

fn int64(out: &mut FieldDocs, rules: &proto::Int64Rules, field: &str) -> Result<(), DocsError> {
    if rules.r#const.is_some()
        || !rules.r#in.is_empty()
        || !rules.not_in.is_empty()
        || !rules.example.is_empty()
        || !rules.__buffa_unknown_fields.is_empty()
    {
        return Err(unknown(field, "int64"));
    }
    let (mut gte, mut lte, mut gt, mut lt) = (None, None, None, None);
    match rules.greater_than.as_ref() {
        Some(int64rules::GreaterThan::Gt(value)) => gt = Some(*value),
        Some(int64rules::GreaterThan::Gte(value)) => gte = Some(*value),
        None => {}
    }
    match rules.less_than.as_ref() {
        Some(int64rules::LessThan::Lt(value)) => lt = Some(*value),
        Some(int64rules::LessThan::Lte(value)) => lte = Some(*value),
        None => {}
    }
    bounds(gte, lte, gt, lt, &mut out.sentences);
    Ok(())
}

fn double(out: &mut FieldDocs, rules: &proto::DoubleRules, field: &str) -> Result<(), DocsError> {
    if rules.r#const.is_some()
        || !rules.r#in.is_empty()
        || !rules.not_in.is_empty()
        || !rules.example.is_empty()
        || !rules.__buffa_unknown_fields.is_empty()
    {
        return Err(unknown(field, "double"));
    }
    let (mut gte, mut lte, mut gt, mut lt) = (None, None, None, None);
    match rules.greater_than.as_ref() {
        Some(double_rules::GreaterThan::Gt(value)) => gt = Some(*value),
        Some(double_rules::GreaterThan::Gte(value)) => gte = Some(*value),
        None => {}
    }
    match rules.less_than.as_ref() {
        Some(double_rules::LessThan::Lt(value)) => lt = Some(*value),
        Some(double_rules::LessThan::Lte(value)) => lte = Some(*value),
        None => {}
    }
    bounds(gte, lte, gt, lt, &mut out.sentences);
    Ok(())
}

fn bounds<T: Display + Copy>(
    gte: Option<T>,
    lte: Option<T>,
    gt: Option<T>,
    lt: Option<T>,
    out: &mut Vec<String>,
) {
    match (gte, lte) {
        (Some(low), Some(high)) => out.push(format!("{low} to {high}.")),
        (Some(low), None) => out.push(format!("{low} or more.")),
        (None, Some(high)) => out.push(format!("{high} or less.")),
        (None, None) => {}
    }
    if let Some(value) = gt {
        out.push(format!("More than {value}."));
    }
    if let Some(value) = lt {
        out.push(format!("Less than {value}."));
    }
}

fn repeated(
    doc: &Doc<'_>,
    out: &mut FieldDocs,
    rules: &proto::RepeatedRules,
    field: &str,
) -> Result<(), DocsError> {
    if !rules.__buffa_unknown_fields.is_empty() {
        return Err(unknown(field, "repeated"));
    }
    if let Some(items) = rules.items.as_option() {
        let item = field_rules(doc, items, field)?;
        if item.required {
            return Err(unknown(field, "required item"));
        }
        for sentence in item.sentences {
            out.sentences.push(format!("Each item: {sentence}"));
        }
    }
    if let Some(n) = rules.min_items {
        if n >= 1 {
            out.required = true;
        }
        if n > 0 {
            out.sentences.push(format!("At least {n} items."));
        }
    }
    if let Some(n) = rules.max_items {
        out.sentences.push(format!("At most {n} items."));
    }
    if rules.unique == Some(true) {
        out.sentences.push("No duplicates.".to_owned());
    }
    Ok(())
}

fn field_mask(
    doc: &Doc<'_>,
    out: &mut FieldDocs,
    rules: &proto::FieldMaskRules,
    field: &str,
) -> Result<(), DocsError> {
    if rules.r#const.is_set()
        || !rules.not_in.is_empty()
        || !rules.example.is_empty()
        || !rules.__buffa_unknown_fields.is_empty()
    {
        return Err(unknown(field, "field mask"));
    }
    if !rules.r#in.is_empty() {
        let names = rules
            .r#in
            .iter()
            .map(|name| format!("`{name}`"))
            .collect::<Vec<_>>()
            .join(", ");
        out.sentences
            .push(doc.rewrite(&format!("Allowed fields: {names}.")));
    }
    Ok(())
}

fn enumeration(
    doc: &Doc<'_>,
    out: &mut FieldDocs,
    rules: &proto::EnumRules,
    field: &str,
) -> Result<(), DocsError> {
    if rules.r#const.is_some() || !rules.r#in.is_empty() || !rules.example.is_empty() {
        return Err(unknown(field, "enum"));
    }
    if !rules.not_in.is_empty() && rules.not_in != [0] {
        return Err(unknown(field, "enum not_in"));
    }
    for field_rule in &rules.__buffa_unknown_fields.0 {
        let text = doc
            .schema
            .predefined_rule("buf.validate.EnumRules", field_rule.number)
            .ok_or_else(|| unknown(field, "enum extension"))?;
        out.sentences.push(sentence(doc, text));
    }
    Ok(())
}
