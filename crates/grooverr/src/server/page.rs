//! Pages of a list. The token has the place in the list, so that nothing is kept between two calls (ADR-0027).

use grooverr_core::id::sha256;
use rusqlite::{Connection, Row, params_from_iter, types::Value};

use crate::server::{
    error::{self, Error},
    secret,
};

const DEFAULT_SIZE: i32 = 50;
const MAX_SIZE: i32 = 1000;

/// One page of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// How many results it can have.
    pub size: i64,
    /// How many are on the pages before.
    pub offset: i64,
    /// Gives `random` the same order on all pages.
    pub seed: i64,
    /// The values of the request that must stay the same.
    same: String,
}

impl Page {
    /// Reads the size and the token of a request. `same` has the values that decide what is in the list, such as the filter.
    ///
    /// # Errors
    ///
    /// `INVALID_PAGE_TOKEN` if the token is not ours, or came with other values.
    pub fn new(size: Option<i32>, token: Option<&str>, same: &[&str]) -> Result<Self, Error> {
        // As a list, so that `a` and `bc` are not the same as `ab` and `c`.
        let same = sha256(format!("{same:?}").as_bytes())[..12].to_owned();
        let size = match size.unwrap_or_default() {
            0 => DEFAULT_SIZE,
            size => size.min(MAX_SIZE),
        };
        let (offset, seed) = match token {
            None | Some("") => (0, new_seed()),
            Some(token) => read(token, &same).ok_or_else(error::invalid_page_token)?,
        };
        Ok(Self {
            size: size.into(),
            offset,
            seed,
            same,
        })
    }

    /// The token of the page after this one, or an empty one if this is the last of `total` results.
    #[must_use]
    pub fn next_token(&self, total: i64) -> String {
        let next = self.offset + self.size;
        if next >= total {
            return String::new();
        }
        format!("{next}-{}-{}", self.seed, self.same)
    }

    /// The end of the query that sorts the results.
    #[must_use]
    pub fn limit(&self) -> String {
        format!("LIMIT {} OFFSET {}", self.size, self.offset)
    }

    /// Reads one page. `count` counts all results, and `select` has the [`limit`](Self::limit) in it. Both take the same `values`.
    ///
    /// # Errors
    ///
    /// If the database cannot be read.
    pub fn read<T>(
        &self,
        conn: &Connection,
        count: &str,
        select: &str,
        values: &[Value],
        from_row: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Rows<T>, Error> {
        self.read_ordered(conn, count, select, values, &[], from_row)
    }

    /// As [`read`](Self::read), with extra values for the order of the select.
    ///
    /// # Errors
    ///
    /// If the database cannot be read.
    pub fn read_ordered<T>(
        &self,
        conn: &Connection,
        count: &str,
        select: &str,
        values: &[Value],
        order_values: &[Value],
        from_row: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Rows<T>, Error> {
        let total = conn.query_row(count, params_from_iter(values), |row| row.get(0))?;
        let mut all = values.to_vec();
        all.extend_from_slice(order_values);
        let mut rows = conn.prepare(select)?;
        let rows = rows.query_map(params_from_iter(all), from_row)?;
        Ok(Rows {
            results: rows.collect::<Result<_, _>>()?,
            next_token: Some(self.next_token(total)),
            total_size: Some(total_size(total)),
        })
    }
}

/// What is on one page of a list, as the answers have it.
#[derive(Debug)]
pub struct Rows<T> {
    /// The results on this page.
    pub results: Vec<T>,
    /// The token of the next page.
    pub next_token: Option<String>,
    /// How many results there are on all pages.
    pub total_size: Option<i32>,
}

/// How many results there are, as the answers have it.
#[must_use]
pub fn total_size(total: i64) -> i32 {
    i32::try_from(total).unwrap_or(i32::MAX)
}

fn read(token: &str, same: &str) -> Option<(i64, i64)> {
    let mut parts = token.splitn(3, '-');
    let offset = parts.next()?.parse::<u32>().ok()?;
    let seed = parts.next()?.parse::<u32>().ok()?;
    (parts.next()? == same).then_some((offset.into(), seed.into()))
}

fn new_seed() -> i64 {
    let random = u32::from_str_radix(&secret::random()[..8], 16);
    random.expect("8 digits of a hash are a number").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_follow_each_other() {
        let first = Page::new(Some(2), None, &["filter"]).unwrap();
        assert_eq!((first.size, first.offset), (2, 0));
        let token = first.next_token(3);
        let second = Page::new(Some(2), Some(&token), &["filter"]).unwrap();
        assert_eq!((second.offset, second.seed), (2, first.seed));
        assert_eq!(second.next_token(3), "");
    }

    #[test]
    fn a_token_needs_the_same_values() {
        let token = Page::new(Some(1), None, &["a", "bc"])
            .unwrap()
            .next_token(5);
        for (token, same) in [
            (token.as_str(), ["ab", "c"]),
            ("x", ["a", "bc"]),
            ("-1-0-0", ["a", "bc"]),
        ] {
            Page::new(Some(1), Some(token), &same).unwrap_err();
        }
    }

    #[test]
    fn a_page_is_never_too_large() {
        assert_eq!(Page::new(None, None, &[]).unwrap().size, 50);
        assert_eq!(Page::new(Some(5000), None, &[]).unwrap().size, 1000);
    }
}
