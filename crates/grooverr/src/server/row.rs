//! From the columns of a row to the fields of a message. All `from_row` functions use these.

use std::time::SystemTime;

use buffa::{EnumValue, Enumeration};
use buffa_types::google::protobuf::Timestamp;
use grooverr_proto::v1::Problem;
use rusqlite::{
    Row,
    types::{FromSqlError, Type},
};

/// A column with a time.
///
/// # Errors
///
/// If there is no such column, or it has no time.
pub fn time(row: &Row<'_>, column: &str) -> rusqlite::Result<Option<Timestamp>> {
    let Some(text) = row.get::<_, Option<String>>(column)? else {
        return Ok(None);
    };
    let time = text
        .parse::<jiff::Timestamp>()
        .map_err(|error| wrong(row, column, error))?;
    let time = SystemTime::try_from(time).map_err(|error| wrong(row, column, error))?;
    Ok(Some(time.into()))
}

/// A column with the name of an enum value.
///
/// # Errors
///
/// If there is no such column, or the schema does not have the name.
pub fn value<E: Enumeration>(
    row: &Row<'_>,
    column: &str,
) -> rusqlite::Result<Option<EnumValue<E>>> {
    let Some(name) = row.get::<_, Option<String>>(column)? else {
        return Ok(None);
    };
    let value =
        E::from_proto_name(&name).ok_or_else(|| wrong(row, column, FromSqlError::InvalidType))?;
    Ok(Some(value.into()))
}

/// A column that always has the name of an enum value.
///
/// # Errors
///
/// If there is no such column, it is not set, or the schema does not have the name.
pub fn known<E: Enumeration>(row: &Row<'_>, column: &str) -> rusqlite::Result<E> {
    let value = value::<E>(row, column)?.and_then(|value| value.as_known());
    value.ok_or_else(|| wrong(row, column, FromSqlError::InvalidType))
}

/// The name of an enum value, for a column.
#[must_use]
pub fn name(value: impl Enumeration) -> &'static str {
    value.proto_name()
}

/// The column `problems`.
///
/// # Errors
///
/// If there is no such column, or it is not a list of problems.
pub fn problems(row: &Row<'_>) -> rusqlite::Result<Vec<Problem>> {
    let json = row.get::<_, String>("problems")?;
    serde_json::from_str(&json).map_err(|error| wrong(row, "problems", error))
}

fn wrong(
    row: &Row<'_>,
    column: &str,
    error: impl std::error::Error + Send + Sync + 'static,
) -> rusqlite::Error {
    let index = row.as_ref().column_index(column).unwrap_or_default();
    rusqlite::Error::FromSqlConversionFailure(index, Type::Text, Box::new(error))
}
