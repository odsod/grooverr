//! Filters and orders of lists: from CEL to SQL (ADR-0013, ADR-0027).
//!
//! A list has one [`Table`] with its fields, functions and lists, and their SQL. The same table makes the error for what is
//! not supported. All values are parameters, so no text of a client gets into the SQL.
//!
//! No comparison gives SQL's `NULL`. So `!` always means the opposite: `!(x < 5)` finds what has no `x`.

use std::{fmt::Write, ops::RangeInclusive};

use buffa::Enumeration;
use cel::{
    common::ast::{
        CallExpr, ComprehensionExpr, Expr, IdedExpr, LiteralValue, SourceInfo, operators,
    },
    parser::Parser,
};
use grooverr_core::text::fold;
use rusqlite::{Connection, types::Value};

use crate::server::{
    caller::Caller,
    error::{self, Error},
    prepare::to_snake_case,
    time,
};

/// What the filter of a list supports.
#[derive(Debug)]
pub struct Table {
    /// Its fields.
    pub fields: &'static [Field],
    /// Questions about other resources, such as `in_playlist()`.
    pub functions: &'static [Function],
    /// Lists in it that have `exists()`, such as `steps`.
    pub lists: &'static [List],
}

/// A field that a filter can name.
#[derive(Debug, Clone, Copy)]
pub struct Field {
    /// Such as `stats.jump_count`. The size of a list is a field too: `problems.size()`.
    pub name: &'static str,
    /// Where it is.
    pub sql: &'static str,
    /// What can be done with it.
    pub kind: Kind,
}

/// Two lists of fields as one, for a table that shares some with another. `N` is how many both have.
#[must_use]
pub const fn join<const N: usize>(first: &[Field], second: &[Field]) -> [Field; N] {
    let mut all = [first[0]; N];
    let mut i = 0;
    while i < N {
        all[i] = if i < first.len() {
            first[i]
        } else {
            second[i - first.len()]
        };
        i += 1;
    }
    all
}

/// What can be done with a field. All of one kind have the same operators.
#[derive(Debug, Clone, Copy)]
pub enum Kind {
    /// `==`, `!=`, `in`, `contains()` and `startsWith()`. Capitals count.
    Text,
    /// `==`, `!=`, `in` and `startsWith()`. With the table and the column that have it, a path that is not there is an error.
    Path(Option<(&'static str, &'static str)>),
    /// The name of a value of an enum: `==`, `!=` and `in`. The function gives all names.
    Name(fn() -> Vec<&'static str>),
    /// `==`, `!=`, `<`, `<=`, `>` and `>=`.
    Number,
    /// As a number, with `timestamp("2026-12-01T00:00:00Z")`.
    Time,
    /// True or false, also with nothing after it: `has_lua`.
    Flag,
    /// A JSON list of texts: `"DANCE_SINGLE" in steps_types`.
    Texts,
    /// Only `== null` and `!= null`.
    Message,
}

/// A question with arguments. Its SQL has one `?` for each argument, and should have the form `x IN (SELECT ...)`: with
/// `EXISTS`, SQLite can choose a slow way.
#[derive(Debug)]
pub struct Function {
    /// Such as `in_playlist`.
    pub name: &'static str,
    /// What it takes, in their order.
    pub arguments: [Option<Argument>; 3],
    /// True for what is asked for, or the number that it gives.
    pub sql: &'static str,
    /// True if it gives a number to compare, such as `chart_count()`.
    pub number: bool,
    /// The SQL of the default order that it sets, with `?` for its first value, and how often that value is used.
    pub order: Option<(&'static str, usize)>,
}

/// What a function takes.
#[derive(Debug, Clone, Copy)]
pub enum Argument {
    /// The path of a resource by its table and column, such as `("playlist", "path")`. The SQL compares it with `GLOB`,
    /// because a `-` in it means any.
    Path(&'static str, &'static str),
    /// The exact path of a resource by its table and column, without `-` as any.
    ExactPath(&'static str, &'static str),
    /// A path that no table checks, with `-` as any, such as a ranking in a saved answer.
    AnyPath,
    /// Words to search for, for FTS5. The start of a word is enough.
    Words,
    /// Text without capitals and accents.
    Folded,
    /// A number.
    Number,
    /// The name of a value of an enum, as for [`Kind::Name`].
    Name(fn() -> Vec<&'static str>),
}

/// A list in the resource.
#[derive(Debug)]
pub struct List {
    /// Such as `steps`.
    pub name: &'static str,
    /// True if one of them fits. `{}` stands for the condition.
    pub sql: &'static str,
    /// The fields of one of them.
    pub fields: &'static [Field],
}

/// A filter as SQL.
#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    /// For after `WHERE`. True without a filter.
    pub sql: String,
    /// The values for the `?` in it, in their order.
    pub values: Vec<Value>,
    /// The filter with real paths in place of `me`, for a filter that is saved and used later without a caller.
    pub filter: String,
    /// The words of `search()`, if the filter has it.
    pub search: Option<String>,
    /// Paths required with `==` outside `||` and `!`.
    pub exact_paths: Vec<(&'static str, String)>,
    /// The order that a function sets as the default, such as `in_ranking()`.
    pub order: Option<DefaultOrder>,
    /// The step artist whose credits the filter asks a site for, if it has `has_songs_by()`.
    pub credit: Option<String>,
    /// The exact ranking path that `in_ranking()` names, if it has no `-` wildcard.
    pub ranking: Option<String>,
}

/// The default order of a list, from a function such as `in_ranking()`.
#[derive(Debug, Clone, PartialEq)]
pub struct DefaultOrder {
    /// SQL for after `ORDER BY`, with `?` for each value.
    pub sql: String,
    /// The values for the `?` in `sql`.
    pub values: Vec<Value>,
}

/// The names of all values of an enum, for [`Kind::Name`].
#[must_use]
pub fn names<E: Enumeration + 'static>() -> Vec<&'static str> {
    // The first value is never used.
    E::values()
        .iter()
        .skip(1)
        .map(Enumeration::proto_name)
        .collect()
}

/// Turns the filter of a request into SQL.
///
/// # Errors
///
/// `INVALID_FILTER` if we do not support it, and `NOT_FOUND` for a path that is not there.
pub fn compile(
    conn: &Connection,
    table: &Table,
    caller: &Caller,
    filter: Option<&str>,
) -> Result<Condition, Error> {
    let filter = filter.unwrap_or_default();
    if filter.trim().is_empty() {
        return Ok(Condition {
            sql: "TRUE".to_owned(),
            values: Vec::new(),
            filter: String::new(),
            search: None,
            exact_paths: Vec::new(),
            order: None,
            credit: None,
            ranking: None,
        });
    }
    let (expression, source) = match Parser::new().parse_with_source_info(filter) {
        Ok(parsed) => parsed,
        Err(errors) => {
            let error = errors.errors.first();
            let position =
                error.map_or(0, |error| position_of(filter, place_of(filter, error.pos)));
            let reason = error.map_or("it is no CEL", |error| error.msg.as_str());
            return Err(unsupported(
                table,
                position,
                &format!("It cannot be read: {reason}."),
            ));
        }
    };
    let mut compiler = Compiler {
        conn,
        table,
        caller,
        source: &source,
        sql: String::new(),
        values: Vec::new(),
        replaced: Vec::new(),
        search: None,
        exact_paths: Vec::new(),
        order: None,
        credit: None,
        ranking: None,
        in_ranking: false,
        in_disjunction: false,
    };
    let fields = Scope {
        variable: None,
        fields: table.fields,
    };
    compiler.condition(&expression, &fields)?;
    let Compiler {
        sql,
        values,
        mut replaced,
        search,
        exact_paths,
        order,
        credit,
        ranking,
        ..
    } = compiler;
    let mut filter = filter.to_owned();
    // From the end, so that the other places stay right.
    replaced.sort_by_key(|(place, _)| std::cmp::Reverse(*place.start()));
    for (place, path) in replaced {
        filter.replace_range(place, &format!("\"{path}\""));
    }
    Ok(Condition {
        sql,
        values,
        filter,
        search,
        exact_paths,
        order,
        credit,
        ranking,
    })
}

fn unsupported(table: &Table, position: usize, description: &str) -> Error {
    error::invalid_filter("filter", position, description, &supported(table))
}

/// All that can stand in a filter, as in the comments of the schema.
#[must_use]
pub fn supported(table: &Table) -> Vec<String> {
    let mut all = Vec::new();
    for field in table.fields {
        all.push(field.name.to_owned());
        if matches!(field.kind, Kind::Texts) {
            all.push(format!("{}.size()", field.name));
        }
    }
    all.extend(
        table
            .functions
            .iter()
            .map(|function| format!("{}()", function.name)),
    );
    all.extend(table.lists.iter().map(|list| {
        let fields = list
            .fields
            .iter()
            .map(|field| field.name)
            .collect::<Vec<_>>();
        format!("{}.exists() with {}", list.name, fields.join(" and "))
    }));
    all
}

struct FoundField {
    name: String,
    static_name: &'static str,
    sql: String,
    kind: Kind,
}

/// The names that count at one place in the filter.
struct Scope {
    /// The `s` in `steps.exists(s, ...)`.
    variable: Option<String>,
    fields: &'static [Field],
}

struct Compiler<'a> {
    conn: &'a Connection,
    table: &'a Table,
    caller: &'a Caller,
    source: &'a SourceInfo,
    sql: String,
    values: Vec<Value>,
    /// The places with `me`, and the real path.
    replaced: Vec<(RangeInclusive<usize>, String)>,
    /// The words of `search()`, if it was used.
    search: Option<String>,
    /// Paths required with `==` outside `||` and `!`.
    exact_paths: Vec<(&'static str, String)>,
    /// The default order that a function set.
    order: Option<DefaultOrder>,
    /// The step artist whose credits the filter asks a site for.
    credit: Option<String>,
    ranking: Option<String>,
    /// True if `in_ranking()` was used.
    in_ranking: bool,
    /// True inside `||` or `!`, where `search()` may not be.
    in_disjunction: bool,
}

impl Compiler<'_> {
    fn condition(&mut self, expression: &IdedExpr, scope: &Scope) -> Result<(), Error> {
        match &expression.expr {
            Expr::Call(call) => self.call(expression, call, scope),
            Expr::Comprehension(exists) => self.exists(expression, exists),
            Expr::Ident(_) | Expr::Select(_) => {
                let field = self.field(expression, scope)?;
                let Kind::Flag = field.kind else {
                    return Err(self.wrong(
                        expression,
                        &format!("`{}` must be compared with something.", field.name),
                    ));
                };
                self.push(&format!("ifnull({}, FALSE)", field.sql));
                Ok(())
            }
            Expr::Literal(LiteralValue::Boolean(value)) => {
                self.push(if *value.inner() { "TRUE" } else { "FALSE" });
                Ok(())
            }
            Expr::Literal(_)
            | Expr::List(_)
            | Expr::Map(_)
            | Expr::Struct(_)
            | Expr::Unspecified => Err(self.wrong(expression, "This is no condition.")),
        }
    }

    fn call(&mut self, expression: &IdedExpr, call: &CallExpr, scope: &Scope) -> Result<(), Error> {
        match (
            call.func_name.as_str(),
            call.target.as_deref(),
            call.args.as_slice(),
        ) {
            (operators::LOGICAL_AND, None, [left, right]) => self.both(left, " AND ", right, scope),
            (operators::LOGICAL_OR, None, [left, right]) => {
                let old = self.in_disjunction;
                self.in_disjunction = true;
                let result = self.both(left, " OR ", right, scope);
                self.in_disjunction = old;
                result
            }
            (operators::LOGICAL_NOT, None, [inner]) => {
                self.push("NOT (");
                let old = self.in_disjunction;
                self.in_disjunction = true;
                let result = self.condition(inner, scope);
                self.in_disjunction = old;
                self.push(")");
                result
            }
            (operators::IN, None, [value, list]) => match &list.expr {
                Expr::List(list) => self.is_in(value, &list.elements, scope),
                _ => self.has_text(value, list, scope),
            },
            ("contains" | "startsWith", Some(target), [text]) => {
                self.has_part(call, target, text, scope)
            }
            (operator, None, [field, value]) if comparison(operator).is_some() => self.compare(
                field,
                comparison(operator).expect("just checked"),
                value,
                scope,
            ),
            (name, None, arguments) if scope.variable.is_none() => {
                self.function(expression, name, arguments)
            }
            (name, ..) => Err(self.wrong(
                expression,
                &format!("`{}` is not supported here.", name.trim_matches('_')),
            )),
        }
    }

    fn both(
        &mut self,
        left: &IdedExpr,
        operator: &str,
        right: &IdedExpr,
        scope: &Scope,
    ) -> Result<(), Error> {
        self.push("(");
        self.condition(left, scope)?;
        self.push(operator);
        self.condition(right, scope)?;
        self.push(")");
        Ok(())
    }

    fn compare(
        &mut self,
        left: &IdedExpr,
        operator: &str,
        right: &IdedExpr,
        scope: &Scope,
    ) -> Result<(), Error> {
        let field = self.field(left, scope);
        let function = self.number_function(left, scope);
        let (sql, kind, name, exact_name, extra_values, is_function) = match (field, function) {
            (Ok(field), _) => (
                field.sql,
                field.kind,
                field.name,
                field.static_name,
                Vec::new(),
                false,
            ),
            (Err(_), Some((function, call))) => {
                let name = function.name;
                let call_args = &call.args;
                let values = self.function_values(name, function, call_args)?;
                (
                    function.sql.to_owned(),
                    Kind::Number,
                    name.to_owned(),
                    function.name,
                    values,
                    true,
                )
            }
            (Err(error), None) => return Err(error),
        };
        let equal = matches!(operator, "IS" | "IS NOT");
        let value = match &right.expr {
            Expr::Literal(LiteralValue::Null) if equal => Value::Null,
            _ if !equal && !matches!(kind, Kind::Number | Kind::Time) => {
                return Err(self.wrong(right, &format!("`{name}` has no order: use `==` or `!=`.")));
            }
            _ => self.value(&name, kind, right)?,
        };
        if !is_function
            && !self.in_disjunction
            && scope.variable.is_none()
            && operator == "IS"
            && matches!(kind, Kind::Path(None))
            && let Value::Text(text) = &value
        {
            self.exact_paths.push((exact_name, text.clone()));
        }
        let null = matches!(value, Value::Null);
        self.values.extend(extra_values);
        self.values.push(value);
        if is_function {
            let op = if null {
                operator
            } else {
                match operator {
                    "IS" => "=",
                    "IS NOT" => "!=",
                    other => other,
                }
            };
            self.push(&format!("ifnull(({sql}) {op} ?, FALSE)"));
        } else {
            self.push(&if equal {
                format!("{sql} {operator} ?")
            } else {
                format!("ifnull({sql} {operator} ?, FALSE)")
            });
        }
        Ok(())
    }

    /// `pack in ["packs/a", "packs/b"]`
    fn is_in(&mut self, value: &IdedExpr, items: &[IdedExpr], scope: &Scope) -> Result<(), Error> {
        let field = self.field(value, scope)?;
        if !matches!(field.kind, Kind::Text | Kind::Path(_) | Kind::Name(_)) {
            return Err(self.wrong(value, &format!("`{}` does not support `in`.", field.name)));
        }
        for item in items {
            let item = self.value(&field.name, field.kind, item)?;
            self.values.push(item);
        }
        let marks = vec!["?"; items.len()].join(", ");
        self.push(&format!("ifnull({} IN ({marks}), FALSE)", field.sql));
        Ok(())
    }

    /// `"DANCE_SINGLE" in steps_types`
    fn has_text(&mut self, text: &IdedExpr, list: &IdedExpr, scope: &Scope) -> Result<(), Error> {
        let field = self.field(list, scope)?;
        let (Kind::Texts, Some(text)) = (field.kind, text_of(text)) else {
            return Err(self.wrong(list, "After `in` must be a list, such as `[\"a\", \"b\"]`."));
        };
        self.values.push(text.to_owned().into());
        self.push(&format!(
            "? IN (SELECT value FROM json_each({}))",
            field.sql
        ));
        Ok(())
    }

    fn has_part(
        &mut self,
        call: &CallExpr,
        target: &IdedExpr,
        text: &IdedExpr,
        scope: &Scope,
    ) -> Result<(), Error> {
        let field = self.field(target, scope)?;
        let starts = call.func_name == "startsWith";
        let allowed =
            matches!(field.kind, Kind::Text) || starts && matches!(field.kind, Kind::Path(_));
        let Some(part) = text_of(text).filter(|_| allowed) else {
            return Err(self.wrong(
                target,
                &format!("`{}()` needs a text field and a text.", call.func_name),
            ));
        };
        let part = match field.kind {
            Kind::Path(_) => self.path(text, part, None)?,
            _ => part.to_owned(),
        };
        // Not `LIKE`: there `%` is a sign, and capitals do not count.
        let place = if starts { "= 1" } else { "> 0" };
        self.values.push(part.into());
        self.push(&format!("ifnull(instr({}, ?) {place}, FALSE)", field.sql));
        Ok(())
    }

    fn function(
        &mut self,
        expression: &IdedExpr,
        name: &str,
        arguments: &[IdedExpr],
    ) -> Result<(), Error> {
        let name = to_snake_case(name);
        let Some(function) = self.table.functions.iter().find(|function| {
            function.name == name && function.arguments.iter().flatten().count() == arguments.len()
        }) else {
            let message = if self
                .table
                .functions
                .iter()
                .any(|function| function.name == name)
            {
                format!("`{name}()` has another number of arguments.")
            } else {
                format!("There is no `{name}()` here.")
            };
            return Err(self.wrong(expression, &message));
        };
        if function.number {
            return Err(self.wrong(
                expression,
                &format!("`{name}()` gives a number. Compare it with something."),
            ));
        }
        if name == "search" {
            if self.in_disjunction {
                return Err(self.wrong(expression, "`search()` cannot be inside `||` or `!`."));
            }
            if self.search.is_some() {
                return Err(self.wrong(expression, "`search()` can be used only once."));
            }
            let text = arguments
                .first()
                .and_then(text_of)
                .ok_or_else(|| self.wrong(expression, "`search()` needs words in quotes."))?;
            self.search = Some(text.to_owned());
        }
        if name == "in_ranking" {
            if self.in_disjunction {
                return Err(self.wrong(expression, "`in_ranking()` cannot be inside `||` or `!`."));
            }
            if self.in_ranking {
                return Err(self.wrong(expression, "`in_ranking()` can be used only once."));
            }
            self.in_ranking = true;
        }
        let values = self.function_values(&name, function, arguments)?;
        if name == "in_ranking"
            && let Some(Value::Text(pattern)) = values.first()
            && !pattern.contains('*')
        {
            self.ranking = Some(pattern.clone());
        }
        if name == "has_songs_by" {
            if self.credit.is_some() {
                return Err(self.wrong(expression, "`has_songs_by()` can be used only once."));
            }
            if let Some(Value::Text(path)) = values.first() {
                self.credit = Some(path.clone());
            }
        }
        if let Some((sql, times)) = function.order
            && (self.order.is_none() || name == "in_ranking")
        {
            let first = values.first().cloned().unwrap_or(Value::Null);
            self.order = Some(DefaultOrder {
                sql: sql.to_owned(),
                values: vec![first; times],
            });
        }
        self.values.extend(values);
        self.push(function.sql);
        Ok(())
    }

    fn number_function<'a>(
        &self,
        expression: &'a IdedExpr,
        scope: &Scope,
    ) -> Option<(&'static Function, &'a CallExpr)> {
        if scope.variable.is_some() {
            return None;
        }
        let Expr::Call(call) = &expression.expr else {
            return None;
        };
        if call.target.is_some() {
            return None;
        }
        let name = to_snake_case(&call.func_name);
        self.table
            .functions
            .iter()
            .find(|function| {
                function.name == name
                    && function.arguments.iter().flatten().count() == call.args.len()
                    && function.number
            })
            .map(|function| (function, call))
    }

    fn function_values(
        &mut self,
        name: &str,
        function: &Function,
        arguments: &[IdedExpr],
    ) -> Result<Vec<Value>, Error> {
        let parameters = function.arguments.iter().flatten().copied();
        let mut values = Vec::with_capacity(arguments.len());
        for (argument, argument_expression) in parameters.zip(arguments) {
            let value = match argument {
                Argument::Path(table, column) => {
                    self.path_argument(argument_expression, name, Some((table, column)))?
                }
                Argument::ExactPath(table, column) => {
                    let text = self.text_argument(argument_expression, name, "a path in quotes")?;
                    let real = self.path(argument_expression, text, Some((table, column)))?;
                    real.into()
                }
                Argument::AnyPath => self.path_argument(argument_expression, name, None)?,
                Argument::Words => {
                    let text = self.text_argument(argument_expression, name, "words in quotes")?;
                    text.split_whitespace()
                        .map(|word| format!("\"{}\"*", word.replace('"', "\"\"")))
                        .collect::<Vec<_>>()
                        .join(" ")
                        .into()
                }
                Argument::Folded => self
                    .text_argument(argument_expression, name, "text in quotes")
                    .map(|text| fold(text).into())?,
                Argument::Number => number_of(argument_expression).ok_or_else(|| {
                    self.wrong(argument_expression, &format!("`{name}()` needs a number."))
                })?,
                Argument::Name(names) => {
                    let text = self.text_argument(argument_expression, name, "a name in quotes")?;
                    if !names().contains(&text) {
                        return Err(self.wrong(
                            argument_expression,
                            &format!("`{name}()` needs one of \"{}\".", names().join("\", \"")),
                        ));
                    }
                    text.to_owned().into()
                }
            };
            if let Value::Text(text) = &value
                && text.is_empty()
            {
                return Err(self.wrong(
                    argument_expression,
                    &format!("`{name}()` needs a value that is not empty."),
                ));
            }
            values.push(value);
        }
        Ok(values)
    }

    fn text_argument<'a>(
        &self,
        expression: &'a IdedExpr,
        name: &str,
        what: &str,
    ) -> Result<&'a str, Error> {
        text_of(expression)
            .ok_or_else(|| self.wrong(expression, &format!("`{name}()` needs {what}.")))
    }

    fn path_argument(
        &mut self,
        expression: &IdedExpr,
        name: &str,
        place: Option<(&str, &str)>,
    ) -> Result<Value, Error> {
        let text = text_of(expression).ok_or_else(|| {
            self.wrong(expression, &format!("`{name}()` needs a path in quotes."))
        })?;
        let real = self.path(expression, text, place)?;
        Ok(real
            .split('/')
            .map(or_any)
            .collect::<Vec<_>>()
            .join("/")
            .into())
    }

    /// The parser has already turned `steps.exists(s, ...)` into a loop with `||` in each step.
    fn exists(&mut self, expression: &IdedExpr, exists: &ComprehensionExpr) -> Result<(), Error> {
        let name = name_of(&exists.iter_range).unwrap_or_default();
        let list = self.table.lists.iter().find(|list| list.name == name);
        let condition = match &exists.loop_step.expr {
            Expr::Call(step) if step.func_name == operators::LOGICAL_OR => step.args.last(),
            _ => None,
        };
        let (Some(list), Some(condition)) = (list, condition) else {
            return Err(self.wrong(
                expression,
                "Only `exists()` is supported, and only for some lists.",
            ));
        };
        let (before, after) = list
            .sql
            .split_once("{}")
            .expect("each list has a place for the condition");
        self.push(before);
        self.condition(
            condition,
            &Scope {
                variable: Some(exists.iter_var.clone()),
                fields: list.fields,
            },
        )?;
        self.push(after);
        Ok(())
    }

    fn field(&self, expression: &IdedExpr, scope: &Scope) -> Result<FoundField, Error> {
        let Some(name) = name_of(expression) else {
            return Err(self.wrong(expression, "On the left must be a field."));
        };
        let in_scope = match &scope.variable {
            Some(variable) => name
                .strip_prefix(variable.as_str())
                .and_then(|name| name.strip_prefix('.')),
            None => Some(name.as_str()),
        };
        let in_scope = in_scope
            .ok_or_else(|| self.wrong(expression, &format!("There is no field `{name}` here.")))?;
        if let Some(field) = scope.fields.iter().find(|field| field.name == in_scope) {
            return Ok(FoundField {
                name: field.name.to_owned(),
                static_name: field.name,
                sql: field.sql.to_owned(),
                kind: field.kind,
            });
        }
        if let Some(base) = in_scope.strip_suffix(".size()")
            && let Some(field) = scope
                .fields
                .iter()
                .find(|field| field.name == base && matches!(field.kind, Kind::Texts))
        {
            return Ok(FoundField {
                name: name.clone(),
                static_name: field.name,
                sql: format!("json_array_length({})", field.sql),
                kind: Kind::Number,
            });
        }
        Err(self.wrong(expression, &format!("There is no field `{name}` here.")))
    }

    fn value(&mut self, name: &str, kind: Kind, expression: &IdedExpr) -> Result<Value, Error> {
        let wrong = |what: &str| {
            Err(self.wrong(
                expression,
                &format!("`{name}` must be compared with {what}."),
            ))
        };
        match (kind, &expression.expr) {
            (Kind::Text, _) => match text_of(expression) {
                Some(text) => Ok(text.to_owned().into()),
                None => wrong("a text in quotes"),
            },
            (Kind::Path(table), _) => match text_of(expression) {
                Some(path) => Ok(self.path(expression, path, table)?.into()),
                None => wrong("a path in quotes"),
            },
            (Kind::Name(names), _) => {
                match text_of(expression).filter(|name| names().contains(name)) {
                    Some(name) => Ok(name.to_owned().into()),
                    None => wrong(&format!("one of \"{}\"", names().join("\", \""))),
                }
            }
            (Kind::Number, _) => match number_of(expression) {
                Some(number) => Ok(number),
                None => wrong("a number"),
            },
            (Kind::Time, Expr::Call(call)) if call.func_name == "timestamp" => {
                let time = call
                    .args
                    .first()
                    .and_then(text_of)
                    .and_then(|text| text.parse::<jiff::Timestamp>().ok());
                match time {
                    Some(time) => Ok(time::text(time).into()),
                    None => wrong("a time in RFC 3339"),
                }
            }
            (Kind::Time, _) => wrong("a time, such as `timestamp(\"2026-12-01T00:00:00Z\")`"),
            (Kind::Flag, Expr::Literal(LiteralValue::Boolean(flag))) => Ok((*flag.inner()).into()),
            (Kind::Flag, _) => wrong("`true` or `false`"),
            (Kind::Texts | Kind::Message, _) => wrong("`null` only"),
        }
    }

    /// The real path, if it is there.
    fn path(
        &mut self,
        expression: &IdedExpr,
        path: &str,
        place: Option<(&str, &str)>,
    ) -> Result<String, Error> {
        let real = self.caller.resolve(path)?;
        if real != path
            && let Some((start, end)) = self.source.offset_for(expression.id)
        {
            self.replaced
                .push((start as usize..=end as usize, real.clone()));
        }
        // What has no `/` is a name, such as `ITG`, and a client must hear that a path is needed.
        let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "-_./".contains(letter);
        if !real.contains('/') || !real.chars().all(is_plain) {
            return Err(self.wrong(
                expression,
                "This is no path, such as `packs/itl-online-2024-e29c1c`.",
            ));
        }
        if let Some((table, column)) = place
            && !real.split('/').any(|part| part == "-")
        {
            let sql = format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE {column} = ?)");
            let found = self
                .conn
                .query_row(&sql, [&real], |row| row.get::<_, bool>(0))?;
            found.then_some(()).ok_or_else(|| error::not_found(&real))?;
        }
        Ok(real)
    }

    fn push(&mut self, sql: &str) {
        self.sql.push_str(sql);
    }

    fn wrong(&self, expression: &IdedExpr, description: &str) -> Error {
        let place = self
            .source
            .offset_for(expression.id)
            .map_or(0, |(start, _)| start as usize);
        let position = position_of(&self.source.source, place);
        unsupported(self.table, position, description)
    }
}

/// The parser counts lines and columns from 1, and columns in bytes.
fn place_of(filter: &str, (line, column): (isize, isize)) -> usize {
    let line = usize::try_from(line - 1).unwrap_or_default();
    let before = filter
        .split_inclusive('\n')
        .take(line)
        .map(str::len)
        .sum::<usize>();
    before + usize::try_from(column - 1).unwrap_or_default()
}

/// How many characters are before this byte.
fn position_of(filter: &str, place: usize) -> usize {
    filter
        .char_indices()
        .take_while(|(start, _)| *start < place)
        .count()
}

fn or_any(part: &str) -> &str {
    if part == "-" { "*" } else { part }
}

fn comparison(operator: &str) -> Option<&'static str> {
    match operator {
        operators::EQUALS => Some("IS"),
        operators::NOT_EQUALS => Some("IS NOT"),
        operators::LESS => Some("<"),
        operators::LESS_EQUALS => Some("<="),
        operators::GREATER => Some(">"),
        operators::GREATER_EQUALS => Some(">="),
        _ => None,
    }
}

/// The name of a field in one form, such as `stats.jump_count` or `problems.size()`.
fn name_of(expression: &IdedExpr) -> Option<String> {
    match &expression.expr {
        Expr::Ident(name) => Some(to_snake_case(name)),
        Expr::Select(select) if !select.test => Some(format!(
            "{}.{}",
            name_of(&select.operand)?,
            to_snake_case(&select.field)
        )),
        Expr::Call(call) if call.func_name == "size" && call.args.is_empty() => {
            Some(format!("{}.size()", name_of(call.target.as_deref()?)?))
        }
        Expr::Call(call)
            if call.func_name == "size" && call.target.is_none() && call.args.len() == 1 =>
        {
            Some(format!("{}.size()", name_of(call.args.first()?)?))
        }
        _ => None,
    }
}

fn text_of(expression: &IdedExpr) -> Option<&str> {
    match &expression.expr {
        Expr::Literal(LiteralValue::String(text)) => Some(text.inner()),
        _ => None,
    }
}

fn number_of(expression: &IdedExpr) -> Option<Value> {
    match &expression.expr {
        Expr::Literal(LiteralValue::Int(number)) => Some((*number.inner()).into()),
        Expr::Literal(LiteralValue::Double(number)) => Some((*number.inner()).into()),
        Expr::Call(call) if call.func_name == operators::NEGATE => {
            match number_of(call.args.first()?)? {
                Value::Integer(number) => Some(number.checked_neg()?.into()),
                Value::Real(number) => Some((-number).into()),
                _ => None,
            }
        }
        _ => None,
    }
}

/// One name of an `order_by`, with where it is in SQL.
pub type Order = (&'static str, &'static str);

/// The SQL for after `ORDER BY`. The rules of the schema have checked the names. What is not set comes last.
///
/// `last` makes the order the same on each page, such as `song.path`. `shuffled` is the SQL for `random`.
///
/// # Panics
///
/// If the schema allows a name that `orders` does not have.
#[must_use]
pub fn order(
    order_by: Option<&str>,
    default: &str,
    orders: &[Order],
    shuffled: &str,
    last: &str,
) -> String {
    let mut sql = String::new();
    let order_by = order_by
        .filter(|order_by| !order_by.trim().is_empty())
        .unwrap_or(default);
    for name in order_by.split(',').map(str::trim) {
        if name == "random" {
            return shuffled.to_owned();
        }
        let (name, direction) = name
            .strip_prefix('-')
            .map_or((name, "ASC"), |name| (name, "DESC"));
        let (_, column) = orders
            .iter()
            .find(|(known, _)| *known == name)
            .expect("the schema allows only these");
        write!(sql, "{column} {direction} NULLS LAST, ").expect("a text takes all");
    }
    sql + last
}

#[cfg(test)]
mod tests {
    use grooverr_proto::v1::{Role, Sync};

    use super::*;
    use crate::server::caller::{Login, SignedIn};

    const TABLE: Table = Table {
        fields: &[
            Field {
                name: "display_name",
                sql: "song.title",
                kind: Kind::Text,
            },
            Field {
                name: "pack",
                sql: "song.pack",
                kind: Kind::Path(Some(("pack", "path"))),
            },
            Field {
                name: "api_key",
                sql: "song.api_key",
                kind: Kind::Path(None),
            },
            Field {
                name: "sync",
                sql: "song.sync",
                kind: Kind::Name(names::<Sync>),
            },
            Field {
                name: "length_seconds",
                sql: "song.length",
                kind: Kind::Number,
            },
            Field {
                name: "stats.jump_count",
                sql: "song.jumps",
                kind: Kind::Number,
            },
            Field {
                name: "create_time",
                sql: "song.create_time",
                kind: Kind::Time,
            },
            Field {
                name: "has_lua",
                sql: "song.has_lua",
                kind: Kind::Flag,
            },
            Field {
                name: "tags",
                sql: "song.tags",
                kind: Kind::Texts,
            },
        ],
        functions: &[
            Function {
                name: "in_playlist",
                arguments: [Some(Argument::Path("playlist", "path")), None, None],
                sql: "song.title IN (SELECT title FROM entry WHERE playlist GLOB ?)",
                number: false,
                order: None,
            },
            Function {
                name: "has_step_artist",
                arguments: [Some(Argument::Folded), None, None],
                sql: "instr(song.credit, ?) > 0",
                number: false,
                order: None,
            },
            Function {
                name: "chart_count",
                arguments: [Some(Argument::Number), Some(Argument::Number), None],
                sql: "CASE WHEN song.levels IS NULL THEN NULL ELSE (SELECT COALESCE(sum(json_extract(item.value, '$.chartCount')), 0) FROM json_each(song.levels) item WHERE json_extract(item.value, '$.level') BETWEEN ? AND ?) END",
                number: true,
                order: None,
            },
            Function {
                name: "search",
                arguments: [Some(Argument::Folded), None, None],
                sql: "? IS NOT NULL",
                number: false,
                order: Some(("CASE WHEN song.title = ? THEN 0 ELSE 1 END", 1)),
            },
            Function {
                name: "in_ranking",
                arguments: [Some(Argument::Path("ranking_entry", "ranking")), None, None],
                sql: "song.title IN (SELECT title FROM ranking_entry WHERE ranking GLOB ?)",
                number: false,
                order: Some((
                    "(SELECT MIN(position) FROM ranking_entry WHERE title = song.title AND ranking GLOB ?)",
                    1,
                )),
            },
        ],
        lists: &[List {
            name: "steps",
            sql: "song.title IN (SELECT title FROM steps WHERE {})",
            fields: &[
                Field {
                    name: "level",
                    sql: "steps.level",
                    kind: Kind::Number,
                },
                Field {
                    name: "difficulty",
                    sql: "steps.difficulty",
                    kind: Kind::Text,
                },
            ],
        }],
    };

    const DATA: &str = "
        CREATE TABLE pack (path TEXT); INSERT INTO pack VALUES ('packs/a'), ('packs/b');
        CREATE TABLE playlist (path TEXT); INSERT INTO playlist VALUES ('playlists/p');
        CREATE TABLE entry (playlist TEXT, title TEXT); INSERT INTO entry VALUES ('playlists/p', 'One');
        CREATE TABLE steps (title TEXT, level INTEGER, difficulty TEXT);
        INSERT INTO steps VALUES ('One', 5, 'EASY'), ('One', 9, 'HARD'), ('Two', 7, 'HARD');
        CREATE TABLE song (title TEXT, pack TEXT, api_key TEXT, sync TEXT, length REAL, jumps INTEGER, create_time TEXT,
            has_lua INTEGER, tags TEXT, credit TEXT);
        INSERT INTO song VALUES
            ('One', 'packs/a', 'users/alice/api-keys/k', 'ITG_SYNC', 100, 5, '2026-12-01T00:00:00.000Z', 1, '[\"x\"]', 'emilie'),
            ('Two', 'packs/b', NULL, 'SYNC_UNKNOWN', 200, NULL, '2026-12-02T00:00:00.000Z', NULL, '[]', ''),
            ('50%_O''ne', 'packs/b', NULL, 'ITG_SYNC', NULL, 0, '2026-12-03T00:00:00.000Z', 0, '[\"x\", \"y\"]', '');
    ";

    fn alice() -> Caller {
        let login = Login::ApiKey("users/alice/api-keys/k".to_owned());
        let user = SignedIn {
            user: "users/alice".to_owned(),
            role: Role::MEMBER,
            player: None,
            login: Some(login),
        };
        Caller::user("ListSongs".to_owned(), user)
    }

    fn find(filter: &str) -> Result<Vec<String>, Error> {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(DATA).unwrap();
        let condition = compile(&conn, &TABLE, &alice(), Some(filter))?;
        let mut found = conn
            .prepare(&format!(
                "SELECT title FROM song WHERE {} ORDER BY rowid",
                condition.sql
            ))
            .unwrap();
        let found = found
            .query_map(rusqlite::params_from_iter(condition.values), |row| {
                row.get(0)
            })
            .unwrap();
        Ok(found.map(Result::unwrap).collect())
    }

    #[test]
    fn number_functions_and_ranking_set_the_default_order() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(DATA).unwrap();
        conn.execute_batch(
            "ALTER TABLE song ADD COLUMN levels TEXT;
            UPDATE song SET levels = '[{\"level\": 9, \"chartCount\": 3}, {\"level\": 11, \"chartCount\": 2}]'
                WHERE title = 'One';
            CREATE TABLE ranking_entry (ranking TEXT, title TEXT, position INTEGER);
            INSERT INTO ranking_entry VALUES ('rankings/a', 'Two', 1), ('rankings/a', 'One', 2);",
        )
        .unwrap();
        let run = |filter: &str| -> Result<(Vec<String>, Option<DefaultOrder>), Error> {
            let condition = compile(&conn, &TABLE, &alice(), Some(filter))?;
            let mut statement = conn
                .prepare(&format!(
                    "SELECT title FROM song WHERE {} ORDER BY rowid",
                    condition.sql
                ))
                .unwrap();
            let titles = statement
                .query_map(rusqlite::params_from_iter(condition.values), |row| {
                    row.get(0)
                })
                .unwrap()
                .map(Result::unwrap)
                .collect::<Vec<_>>();
            Ok((titles, condition.order))
        };
        assert_eq!(run("chart_count(9, 11) == 5").unwrap().0, ["One"]);
        assert_eq!(
            run("chart_count(1, 2) >= 1").unwrap().0,
            Vec::<String>::new()
        );
        assert_eq!(run("chart_count(9, 11) < 6").unwrap().0, ["One"]);
        assert_eq!(run("chart_count(9, 11) != 3").unwrap().0, ["One"]);
        assert_eq!(run("chart_count(1, 2) == 0").unwrap().0, ["One"]);
        assert_eq!(run("chart_count(1, 2) <= 2").unwrap().0, ["One"]);
        assert_eq!(run("chart_count(1, 2) >= 0").unwrap().0, ["One"]);
        assert_eq!(run("chart_count(1, 2) != 3").unwrap().0, ["One"]);
        assert_eq!(
            run("chart_count(9, 11) == null").unwrap().0,
            ["Two", "50%_O'ne"]
        );
        let (titles, order) = run(r#"in_ranking("rankings/a")"#).unwrap();
        assert_eq!(titles, ["One", "Two"]);
        let order = order.unwrap();
        assert!(
            order.sql.contains("ranking_entry.position") || order.sql.contains("MIN(position)")
        );
        assert_eq!(order.values, [Value::Text("rankings/a".to_owned())]);
        for filter in [
            r#"in_ranking("rankings/a") && search("One")"#,
            r#"search("One") && in_ranking("rankings/a")"#,
        ] {
            let (_, order) = run(filter).unwrap();
            let order = order.unwrap();
            assert!(
                order.sql.contains("ranking_entry.position") || order.sql.contains("MIN(position)"),
                "{filter}: {order:?}"
            );
            assert_eq!(order.values, [Value::Text("rankings/a".to_owned())]);
        }
        for filter in [
            r#"in_ranking("rankings/none")"#,
            r#"in_ranking("rankings/a") && in_ranking("rankings/a")"#,
            r#"in_ranking("rankings/a") || in_ranking("rankings/a")"#,
            r#"chart_count("DANCE_SINGLE", 9, 11) >= 1"#,
            r"chart_count(9) >= 1",
            r"chart_count(9, 11)",
        ] {
            let error = run(filter).unwrap_err();
            let reason = if filter.contains("rankings/none") {
                "NOT_FOUND"
            } else {
                "INVALID_FILTER"
            };
            assert_eq!(error.reason().proto_name(), reason, "{filter}");
        }
    }

    #[test]
    fn filters_find_the_right_ones() {
        let (one, two, odd) = ("One", "Two", "50%_O'ne");
        for (filter, expected) in [
            ("", vec![one, two, odd]),
            ("true", vec![one, two, odd]),
            ("!true || has_lua", vec![one]),
            ("false", vec![]),
            // Text. A sign of SQL is only a letter.
            (r#"display_name == "One""#, vec![one]),
            (r#"displayName != "One""#, vec![two, odd]),
            (r#"display_name == "50%_O'ne""#, vec![odd]),
            (r#"display_name.startsWith("50%_")"#, vec![odd]),
            (r#"display_name.contains("%")"#, vec![odd]),
            (r#"display_name.contains("one")"#, vec![]),
            (r#"display_name in ["One", "Two"]"#, vec![one, two]),
            ("display_name in []", vec![]),
            // What is not set is not a number, and is found by the opposite.
            ("length_seconds < 150", vec![one]),
            ("!(length_seconds < 150)", vec![two, odd]),
            ("length_seconds == null", vec![odd]),
            ("length_seconds != 100", vec![two, odd]),
            ("length_seconds >= 99.5", vec![one, two]),
            ("length_seconds > -1", vec![one, two]),
            ("stats.jump_count == 0", vec![odd]),
            ("stats.jumpCount != null", vec![one, odd]),
            // Paths, names, times, flags and lists.
            (r#"!(pack in ["packs/a"])"#, vec![two, odd]),
            (r#"api_key == "users/me/api-keys/current""#, vec![one]),
            (r#"api_key.startsWith("users/me/")"#, vec![one]),
            (r#"api_key == "users/bob/api-keys/gone""#, vec![]),
            (r#"!(api_key in ["users/me/api-keys/k"])"#, vec![two, odd]),
            (r#"sync == "ITG_SYNC""#, vec![one, odd]),
            (
                r#"create_time >= timestamp("2026-12-02T01:00:00+01:00")"#,
                vec![two, odd],
            ),
            ("has_lua", vec![one]),
            ("!has_lua", vec![two, odd]),
            ("has_lua == false", vec![odd]),
            (r#""y" in tags"#, vec![odd]),
            ("tags.size() > 0", vec![one, odd]),
            // Functions and lists of messages.
            (r#"in_playlist("playlists/p")"#, vec![one]),
            (r#"!inPlaylist("playlists/-")"#, vec![two, odd]),
            (r#"has_step_artist("ÉMI")"#, vec![one]),
            (
                r#"steps.exists(s, s.level >= 7 && s.difficulty == "HARD")"#,
                vec![one, two],
            ),
            (
                r#"steps.exists(s, s.level == 5 && s.difficulty == "HARD")"#,
                vec![],
            ),
            // `&&` comes before `||`.
            (
                r#"has_lua || display_name == "Two" && length_seconds == 1"#,
                vec![one],
            ),
            (
                r#"(has_lua || display_name == "Two") && length_seconds == 200"#,
                vec![two],
            ),
        ] {
            assert_eq!(find(filter).unwrap(), expected, "{filter}");
        }
    }

    #[test]
    fn what_is_not_supported_is_an_error() {
        for filter in [
            "pack == \"ITG\"",
            "pack.startsWith(\"ITG\")",
            "display_name",
            "display_name == 5",
            "display_name < \"x\"",
            "nope == 1",
            "length_seconds == \"5\"",
            "5 == length_seconds",
            "length_seconds + 1 == 2",
            "length_seconds in [1]",
            "sync == \"ITG\"",
            "create_time > \"2026-12-01\"",
            "create_time > timestamp(\"yesterday\")",
            "nope(\"x\")",
            "in_playlist()",
            "in_playlist(5)",
            "in_playlist(\"playlists/*\")",
            "has_step_artist(\"\")",
            "steps.all(s, s.level > 5)",
            "steps.exists(s, s.nope > 5)",
            "steps.exists(s, length_seconds > 5)",
            "steps.exists(s, in_playlist(\"playlists/p\"))",
            "tags.exists(t, t == \"x\")",
            "has(stats.jump_count)",
            "5",
            "has_lua ? true : false",
            "a == 1 &&",
            "display_name == \"a",
            "has_lua; DROP TABLE song",
        ] {
            let error = find(filter).expect_err(filter);
            assert_eq!(
                error.reason().proto_name(),
                "INVALID_FILTER",
                "{filter}: {error}"
            );
        }
    }

    #[test]
    fn a_path_that_is_not_there_is_an_error() {
        for filter in [
            r#"pack == "packs/c""#,
            r#"in_playlist("playlists/gone")"#,
            r#"in_playlist("players/me")"#,
        ] {
            assert_eq!(
                find(filter).unwrap_err().reason().proto_name(),
                "NOT_FOUND",
                "{filter}"
            );
        }
    }

    #[test]
    fn an_error_says_where() {
        let error = find("display_name == \"é\" && nope == 1")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("character 23")
                && error.contains("`nope`")
                && error.contains("steps.exists() with level"),
            "{error}"
        );
        let error = find("has_lua &&\n  == 1").unwrap_err().to_string();
        assert!(error.contains("character 13"), "{error}");
    }

    #[test]
    fn a_saved_filter_has_no_me() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(DATA).unwrap();
        let filter = r#"display_name != "é users/me" && api_key in ["users/me/api-keys/k", 'users/me'] || has_lua"#;
        let saved = compile(&conn, &TABLE, &alice(), Some(filter))
            .unwrap()
            .filter;
        let expected = r#"display_name != "é users/me" && api_key in ["users/alice/api-keys/k", "users/alice"] || has_lua"#;
        assert_eq!(saved, expected);
    }

    #[test]
    fn orders_become_sql() {
        let orders = [
            ("display_name", "song.title COLLATE NOCASE"),
            ("level", "song.level"),
        ];
        let order = |order_by| {
            order(
                order_by,
                "display_name",
                &orders,
                "shuffle(song.id, ?)",
                "song.path",
            )
        };
        assert_eq!(
            order(None),
            "song.title COLLATE NOCASE ASC NULLS LAST, song.path"
        );
        assert_eq!(
            order(Some("-level, display_name")),
            "song.level DESC NULLS LAST, song.title COLLATE NOCASE ASC NULLS LAST, song.path"
        );
        assert_eq!(order(Some("random")), "shuffle(song.id, ?)");
    }
}
