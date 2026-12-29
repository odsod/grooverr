//! The API reference that the server writes from the schema (ADR-0031).

mod guides;
mod rules;
mod types;

use std::{collections::HashMap, fmt::Write as _, sync::Arc};

use axum::{
    Router,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use buffa::Enumeration as _;
use buffa_descriptor::ServiceDescriptor;
use grooverr_proto::v1::Role;

use crate::server::{
    prepare,
    schema::{Access, Method, Schema, TypeId},
};

const INDEX_INTRO: &str = include_str!("index-intro.md");

/// What a request for a page can fail with.
#[derive(Debug)]
pub enum DocsError {
    /// No method, type or service has that name.
    NotFound {
        /// The name that was asked for.
        name: String,
        /// The closest name that the docs have.
        nearest: Option<String>,
    },
    /// The schema has something that the renderer does not know.
    Render(String),
}

impl DocsError {
    pub(crate) fn render(message: impl Into<String>) -> Self {
        Self::Render(message.into())
    }
}

impl std::fmt::Display for DocsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound { name, nearest } => match nearest {
                Some(nearest) => {
                    write!(f, "There is no page `{name}`. Did you mean `{nearest}`?")
                }
                None => write!(f, "There is no page `{name}`."),
            },
            Self::Render(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for DocsError {}

/// The schema as it reads on a page.
pub(crate) struct Doc<'a> {
    /// What the schema says.
    pub schema: &'a Schema,
    names: HashMap<String, String>,
}

impl<'a> Doc<'a> {
    fn new(schema: &'a Schema) -> Self {
        let mut names = HashMap::new();
        for message in schema.pool().messages() {
            if !message.full_name().starts_with("grooverr.") {
                continue;
            }
            for field in message.fields() {
                names.insert(field.name().to_owned(), field.json_name().to_owned());
            }
        }
        Self { schema, names }
    }

    /// The comment of a full name, with field names in backticks as in answers.
    ///
    /// # Errors
    ///
    /// If the schema has no comment there.
    pub(crate) fn text(&self, full_name: &str) -> Result<String, DocsError> {
        let comment = self
            .schema
            .comment(full_name)
            .ok_or_else(|| DocsError::render(format!("no comment for `{full_name}`")))?;
        if comment.trim().is_empty() {
            return Err(DocsError::render(format!(
                "empty comment for `{full_name}`"
            )));
        }
        Ok(self.rewrite(comment))
    }

    /// The names of fields in backticks in the lowerCamel form of answers.
    pub(crate) fn rewrite(&self, mut text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        while let Some((before, after)) = text.split_once('`') {
            out.push_str(before);
            out.push('`');
            let Some((inside, rest)) = after.split_once('`') else {
                out.push_str(after);
                return out;
            };
            for token in inside.split_inclusive(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                let word = token.trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_');
                out.push_str(self.names.get(word).map_or(word, String::as_str));
                out.push_str(&token[word.len()..]);
            }
            out.push('`');
            text = rest;
        }
        out.push_str(text);
        out
    }
}

/// The index: how to call, and every method by service.
///
/// # Errors
///
/// If the schema has a comment or rule that the renderer does not know.
pub fn index(schema: &Schema) -> Result<String, DocsError> {
    let doc = Doc::new(schema);
    let mut out = String::from(INDEX_INTRO);
    out.push_str("\n## Guides\n\n");
    for guide in &guides::GUIDES {
        writeln!(
            out,
            "- [{}](/docs/guides/{}): {}",
            guide.title(),
            guide.task,
            guide.summary()
        )
        .expect("a String takes all");
    }
    out.push_str("\n## Methods\n");
    for service in services(schema) {
        let short = short_name(service.full_name());
        writeln!(out, "\n### [{short}](/docs/{short})").expect("a String takes all");
        for method in service.methods() {
            let Some(method) = schema.method_named(method.name()) else {
                continue;
            };
            out.push_str(&method_line(&doc, method)?);
        }
    }
    Ok(out)
}

/// One line of a method in the index and on the page of its service.
fn method_line(doc: &Doc<'_>, method: &Method) -> Result<String, DocsError> {
    let comment = doc.text(&format!("{}.{}", method.service, method.name))?;
    let first = first_sentence(&comment);
    let role = role_text(method.access);
    Ok(format!(
        "- [{}](/docs/{}): {role}. {first}\n",
        method.name, method.name
    ))
}

/// A page for one or more names, separated by `,`.
///
/// # Errors
///
/// If a name is not there, or the schema has a comment or rule that the renderer does not know.
pub fn page(schema: &Schema, query: &str) -> Result<String, DocsError> {
    let doc = Doc::new(schema);
    let targets = targets(schema);
    let mut selected = Vec::new();
    for name in query
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        selected.push(find(&targets, name)?);
    }
    if selected.is_empty() {
        return Err(DocsError::NotFound {
            name: query.to_owned(),
            nearest: None,
        });
    }
    let mut heads = String::new();
    let mut roots = Vec::new();
    for target in selected {
        match target {
            Target::Method(method) => {
                heads.push_str(&method_head(schema, &doc, method)?);
                roots.push(TypeId::Message(method.input));
                if schema.pool().message(method.output).full_name() != "google.protobuf.Empty" {
                    roots.push(TypeId::Message(method.output));
                }
            }
            Target::Type(id) => {
                let name = schema
                    .type_id_name(id)
                    .ok_or_else(|| DocsError::render("a type is not in the API"))?;
                let used = types::used_by(schema, id);
                let used = if used.is_empty() {
                    "none".to_owned()
                } else {
                    used.iter()
                        .map(|method| format!("[{method}](/docs/{method})"))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                write!(heads, "# {name}\n\nUsed by: {used}\n\n").expect("a String takes all");
                roots.push(id);
            }
            Target::Service(service) => heads.push_str(&service_page(schema, &doc, service)?),
        }
    }
    if roots.is_empty() {
        return Ok(heads);
    }
    let body = types::render(&doc, &roots)?;
    Ok(format!("{heads}```ts\n{body}```\n"))
}

/// The services of `grooverr.v1`, in name order.
fn services(schema: &Schema) -> Vec<&ServiceDescriptor> {
    let mut services = schema
        .pool()
        .services()
        .iter()
        .filter(|service| service.full_name().starts_with("grooverr.v1."))
        .collect::<Vec<_>>();
    services.sort_by_key(|service| service.full_name());
    services
}

#[derive(Clone, Copy)]
enum Target<'a> {
    Method(&'a Method),
    Type(TypeId),
    Service(&'a ServiceDescriptor),
}

/// Everything that has a page, with its name.
fn targets(schema: &Schema) -> Vec<(String, Target<'_>)> {
    let methods = schema.methods().into_values();
    let types = schema.all_types().into_iter();
    let services = services(schema).into_iter();
    methods
        .map(|method| (method.name.clone(), Target::Method(method)))
        .chain(types.map(|(name, id)| (name, Target::Type(id))))
        .chain(services.map(|service| (short_name(service.full_name()), Target::Service(service))))
        .collect()
}

/// The target with this name, in any of its forms.
fn find<'a>(targets: &[(String, Target<'a>)], name: &str) -> Result<Target<'a>, DocsError> {
    let key = short_name(name);
    if let Some((_, target)) = targets
        .iter()
        .find(|(other, _)| other.eq_ignore_ascii_case(&key))
    {
        return Ok(*target);
    }
    let nearest = prepare::nearest(&key, targets.iter().map(|(other, _)| other.as_str()));
    Err(DocsError::NotFound {
        name: name.to_owned(),
        nearest: nearest.map(ToOwned::to_owned),
    })
}

/// The page of a service: its comment and the method lines of the index.
fn service_page(
    schema: &Schema,
    doc: &Doc<'_>,
    service: &ServiceDescriptor,
) -> Result<String, DocsError> {
    let short = short_name(service.full_name());
    let comment = doc.text(service.full_name())?;
    let mut out = format!("# {short}\n\n{comment}\n\n");
    for method in service.methods() {
        let Some(method) = schema.method_named(method.name()) else {
            continue;
        };
        out.push_str(&method_line(doc, method)?);
    }
    Ok(out)
}

fn method_head(schema: &Schema, doc: &Doc<'_>, method: &Method) -> Result<String, DocsError> {
    let input = schema
        .type_id_name(TypeId::Message(method.input))
        .ok_or_else(|| DocsError::render("a request type is not in the API"))?;
    let output = if schema.pool().message(method.output).full_name() == "google.protobuf.Empty" {
        "nothing".to_owned()
    } else {
        let name = schema
            .type_id_name(TypeId::Message(method.output))
            .ok_or_else(|| DocsError::render("an answer type is not in the API"))?;
        format!("`{name}`")
    };
    let comment = doc.text(&format!("{}.{}", method.service, method.name))?;
    let writes = if method.writes { " Changes data." } else { "" };
    Ok(format!(
        "# {}\n\n`POST /{}/{}` with `{input}`. Answers {output}. {}.{writes}\n\n{comment}\n\n",
        method.name,
        method.service,
        method.name,
        role_text(method.access),
    ))
}

fn role_text(access: Access) -> String {
    let role = |role: Role| {
        let name = role.proto_name();
        let mut chars = name.chars();
        match chars.next() {
            Some(first) => {
                first.to_uppercase().collect::<String>() + &chars.as_str().to_ascii_lowercase()
            }
            None => String::new(),
        }
    };
    match access {
        Access::Public => "Needs no login".to_owned(),
        Access::Role { own, others } if own == others => {
            format!("Needs {}", role(own))
        }
        Access::Role { own, others } => {
            format!(
                "Needs {} for your own, {} for others",
                role(own),
                role(others)
            )
        }
    }
}

fn short_name(name: &str) -> String {
    let name = name.trim().trim_matches('/');
    name.rsplit(['/', '.']).next().unwrap_or(name).to_owned()
}

fn first_sentence(text: &str) -> String {
    let text = text.trim();
    let mut end = None;
    for (i, character) in text.char_indices() {
        if character == '.' {
            let next = text[i + 1..].chars().next();
            if next.is_none_or(char::is_whitespace) {
                end = Some(i + 1);
                break;
            }
        }
    }
    end.map_or_else(|| text.to_owned(), |end| text[..end].to_owned())
}

/// The text of a comment and the rules of a field or type, as `JSDoc`.
pub(crate) fn format_comment(text: &str, rules: &[String], indent: &str) -> String {
    let mut lines = text.split('\n').map(ToOwned::to_owned).collect::<Vec<_>>();
    if !rules.is_empty() {
        let extra = rules.join(" ");
        if lines.len() == 1 {
            if lines[0].is_empty() {
                lines[0] = extra;
            } else {
                lines[0].push(' ');
                lines[0].push_str(&extra);
            }
        } else {
            lines.push(extra);
        }
    }
    if lines.len() == 1 {
        return format!("{indent}/** {} */\n", lines[0]);
    }
    let mut out = format!("{indent}/**\n");
    for line in lines {
        if line.is_empty() {
            writeln!(out, "{indent} *").expect("a String takes all");
        } else {
            writeln!(out, "{indent} * {line}").expect("a String takes all");
        }
    }
    writeln!(out, "{indent} */").expect("a String takes all");
    out
}

/// The routes of the API reference. They need no login.
pub fn router(schema: Arc<Schema>) -> Router {
    Router::new()
        .route("/docs", get(index_route))
        .route("/docs/guides/{task}", get(guide_route))
        .route("/docs/{*names}", get(page_route))
        .route(
            "/.well-known/agent-skills/index.json",
            get(skill_index_route),
        )
        .route(
            "/.well-known/agent-skills/grooverr/SKILL.md",
            get(skill_route),
        )
        .with_state(schema)
}

async fn index_route(State(schema): State<Arc<Schema>>) -> Response {
    match index(&schema) {
        Ok(text) => markdown(StatusCode::OK, text),
        Err(error) => error_response(error),
    }
}

async fn guide_route(Path(task): Path<String>) -> Response {
    if let Some(guide) = guides::GUIDES.iter().find(|guide| guide.task == task) {
        return markdown(StatusCode::OK, guide.text.to_owned());
    }
    let nearest = prepare::nearest(&task, guides::GUIDES.iter().map(|guide| guide.task));
    let link = nearest.map(|nearest| {
        let title = guides::GUIDES
            .iter()
            .find(|guide| guide.task == nearest)
            .map_or(nearest, guides::Guide::title);
        format!("[{title}](/docs/guides/{nearest})")
    });
    not_found("guide", &task, link)
}

async fn skill_index_route() -> Response {
    match guides::skill_index() {
        Ok(json) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/json")],
            json,
        )
            .into_response(),
        Err(error) => error_response(error),
    }
}

async fn skill_route() -> Response {
    markdown(StatusCode::OK, guides::SKILL.to_owned())
}

async fn page_route(State(schema): State<Arc<Schema>>, Path(names): Path<String>) -> Response {
    if names.trim_matches('/').is_empty() {
        return index_route(State(schema)).await;
    }
    match page(&schema, &names) {
        Ok(text) => markdown(StatusCode::OK, text),
        Err(error) => error_response(error),
    }
}

fn error_response(error: DocsError) -> Response {
    match error {
        DocsError::NotFound { name, nearest } => {
            let link = nearest.map(|nearest| format!("[{nearest}](/docs/{nearest})"));
            not_found("page", &name, link)
        }
        DocsError::Render(message) => markdown(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("# Error\n\n{message}\n"),
        ),
    }
}

fn not_found(kind: &str, name: &str, link: Option<String>) -> Response {
    let hint = match link {
        Some(link) => format!("Did you mean {link}? See [/docs](/docs)."),
        None => "See [/docs](/docs).".to_owned(),
    };
    markdown(
        StatusCode::NOT_FOUND,
        format!("# Not found\n\nThere is no {kind} `{name}`. {hint}\n"),
    )
}

fn markdown(status: StatusCode, text: String) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "text/markdown; charset=utf-8")],
        text,
    )
        .into_response()
}
