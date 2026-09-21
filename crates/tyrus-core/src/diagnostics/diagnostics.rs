//! Stable metadata for public compiler diagnostic codes.

#[path = "codes/codes.rs"]
mod codes;

pub use codes::{codes, find, DiagnosticCategory, DiagnosticCode};
