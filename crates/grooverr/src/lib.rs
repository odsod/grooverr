//! Manages songs for DeadSync.
//!
//! Each service of the schema is one module with its name (ADR-0016). `server` has what they share.

pub mod activity;
pub mod api_key;
pub mod app;
pub mod chart;
pub mod course;
pub mod download;
pub mod event;
pub mod favorite;
pub mod game;
pub mod game_profile;
pub mod health_issue;
pub mod job;
pub mod library;
pub mod pack;
pub mod play;
pub mod player;
pub mod playlist;
pub mod publication;
pub mod publication_song;
pub mod publication_stats;
pub mod release;
pub mod series;
pub mod server;
pub mod session;
pub mod site;
pub mod site_play;
pub mod site_profile;
pub mod song;
pub mod song_folder;
pub mod step_artist;
pub mod user;
