//! The types of the API, generated from the schema in `proto/`.
//!
//! Nothing here is written by hand, except the names under which the generated modules are found.

/// The schema with its comments, as a `FileDescriptorSet`.
pub const COMMENTS_BINPB: &[u8] = include_bytes!("gen/grooverr.binpb");

#[rustfmt::skip]
#[path = "gen/errors/mod.rs"]
mod errors;
#[rustfmt::skip]
#[path = "gen/messages/mod.rs"]
mod messages;
#[rustfmt::skip]
#[path = "gen/services/mod.rs"]
mod services;
#[rustfmt::skip]
#[path = "gen/validate/mod.rs"]
mod validate;

// The generated rules look for the messages at `crate::proto`.
use messages as proto;

/// The details of an error of a call.
pub use errors::google::rpc;
/// The messages and services of the API.
pub mod v1 {
    pub use crate::messages::grooverr::v1::*;
    pub use crate::services::grooverr::v1::*;
}

/// The options of the AEPs, which say what is a path and what a request cannot set.
pub use messages::aep::api as aep;
