//! Stable metadata for public compiler diagnostic codes.

mod codes;

pub use codes::{codes, find, DiagnosticCategory, DiagnosticCode, DiagnosticStatus};
