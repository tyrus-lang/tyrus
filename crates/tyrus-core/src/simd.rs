#[path = "simd/simd.rs"]
mod simd;

pub(crate) use simd::simd_builtins;
pub use simd::{ADD_TARGET, DIV_TARGET, MUL_TARGET, SUB_TARGET};
