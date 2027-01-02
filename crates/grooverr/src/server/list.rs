//! A list in memory, filtered, ordered and paged as JSON.

use rusqlite::{Connection, Row};
use serde::Serialize;

use crate::server::{
    error::{self, Error},
    filter::{self, Condition, Order},
    page::{Page, Rows},
};

/// Reads one page of `items` with the `condition` and `order_by` of a request. An empty `order_by` keeps the order of
/// `items`.
///
/// # Errors
///
/// If the items cannot be written as JSON, or the database cannot be read.
pub fn read<T: Clone + Serialize>(
    conn: &Connection,
    items: &[T],
    condition: &Condition,
    order_by: &str,
    orders: &[Order],
    page: &Page,
) -> Result<Rows<T>, Error> {
    let json = serde_json::to_string(items).map_err(|error| error::internal(&error))?;
    let mut values = vec![json.into()];
    values.extend(condition.values.iter().cloned());
    let count = format!(
        "WITH item AS (SELECT value FROM json_each(?)) SELECT count(*) FROM item WHERE {}",
        condition.sql
    );
    let usual = if order_by.trim().is_empty() {
        "key".to_owned()
    } else {
        filter::order(Some(order_by), "", orders, "", "key")
    };
    let (order, order_values) = condition.best_first(Some(order_by), usual);
    let limit = page.limit();
    let sql = format!(
        "WITH item AS (SELECT key, value FROM json_each(?)) SELECT key FROM item WHERE {} ORDER BY {order} {limit}",
        condition.sql
    );
    let from_row = |row: &Row<'_>| Ok(items[row.get::<_, u32>(0)? as usize].clone());
    page.read_ordered(conn, &count, &sql, &values, &order_values, from_row)
}
