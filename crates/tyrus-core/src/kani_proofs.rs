//! Bounded formal proofs for small `tyrus-core` invariants.
//!
//! This module is compiled only by Kani. Keep proofs focused on pure behavior
//! so they remain independent from the full parser and semantic-analysis graph.

use crate::span::Span;

#[kani::proof]
fn span_range_round_trip_preserves_bounds() {
    let start: usize = kani::any();
    let end: usize = kani::any();

    let span = Span::new(start, end);

    assert_eq!(Span::from(span.to_range()), span);
}
