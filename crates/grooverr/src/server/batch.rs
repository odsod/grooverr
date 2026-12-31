//! What the batch methods share: one error that names each request that is wrong (ADR-0013).

use grooverr_proto::v1::ErrorReason;
use rusqlite::Connection;

use super::error::{self, Error, Mistake};

/// What is wrong in the requests of a batch.
#[derive(Debug, Default)]
pub struct Mistakes(Vec<Mistake>);

impl Mistakes {
    /// Adds one, for a field of the request at this place.
    pub fn add(&mut self, place: usize, field: &str, description: impl Into<String>) {
        self.0.push(Mistake {
            field: format!("requests[{place}].{field}"),
            reason: ErrorReason::INVALID_FIELD,
            description: description.into(),
            suggestion: None,
        });
    }

    /// Adds one for something that is not there.
    pub fn add_missing(&mut self, place: usize, field: &str, path: &str) {
        let list_method = error::list_method(path);
        let why = format!("There is no `{path}`. {list_method} gives those that are there.");
        self.add(place, field, why);
    }

    /// Adds one for each path that is not in a table.
    ///
    /// # Errors
    ///
    /// If the database cannot be read.
    pub fn add_missing_paths<'a>(
        &mut self,
        conn: &Connection,
        table: &str,
        paths: impl IntoIterator<Item = &'a String>,
    ) -> Result<(), Error> {
        let mut is_there = conn.prepare(&format!("SELECT 1 FROM {table} WHERE path = ?"))?;
        for (place, path) in paths.into_iter().enumerate() {
            if !is_there.exists([path])? {
                self.add_missing(place, "path", path);
            }
        }
        Ok(())
    }

    /// Goes on only if there are none.
    ///
    /// # Errors
    ///
    /// `INVALID_FIELD`, with all of them.
    pub fn check(self) -> Result<(), Error> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(error::invalid_fields(self.0))
        }
    }
}
