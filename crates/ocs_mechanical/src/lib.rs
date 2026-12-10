//! Portable mechanical identity and flat BOM rules.
//!
//! This crate owns no CAD geometry, IO, UI, clock or global state. Entity IDs
//! are opaque handles supplied by the adapter. Profiles are authoring defaults,
//! not claims of compliance with a published standard.

mod audit;
mod document;
mod model;

pub use model::*;
