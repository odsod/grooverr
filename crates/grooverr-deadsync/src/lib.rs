//! The adapter to the crates of DeadSync (ADR-0007).
//!
//! It turns what they read into the messages of our schema. No type of DeadSync leaves this crate.

pub mod correct;
pub mod course;
pub mod preview;
pub mod profile;
pub mod scan;
pub mod song;
