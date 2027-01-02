//! Tests of the complete server through its API (ADR-0017, ADR-0029).
//!
//! A test that proves a criterion of a PRD has its name first: `players_ac9_...` is AC-9 of `players.md`.

#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first thing that is not as expected"
)]

mod activity;
mod catalogue_hashes;
mod catalogue_more;
mod catalogue_songs;
mod conflict_copies;
mod convert;
mod corrections;
mod courses;
mod detect;
mod docs;
mod downloads;
mod existing_library;
mod favorites;
mod game_profiles;
mod games;
mod health;
mod itgmania;
mod jobs;
mod library;
mod log;
mod movement;
mod organize;
mod players;
mod playlists;
mod plays;
mod plays_of_sites;
mod preview;
mod publications;
mod read_only;
mod schema;
mod search;
mod series_order;
mod server;
mod site_profiles;
mod sites;
mod song_folders;
mod stats;
mod structure;
mod support;
mod sync;
mod videos;
