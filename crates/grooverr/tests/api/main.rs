//! Tests of the complete server through its API (ADR-0017, ADR-0029).
//!
//! A test that proves a criterion of a PRD has its name first: `players_ac9_...` is AC-9 of `players.md`.

#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first thing that is not as expected"
)]

mod activity;
mod catalog;
mod catalog_edit;
mod courses;
mod docs;
mod downloads;
mod existing_library;
mod favorites;
mod health;
mod indexers;
mod log;
mod players;
mod playlists;
mod preview;
mod projections;
mod rankings;
mod schema;
mod scores;
mod server;
mod stats;
mod structure;
mod support;
