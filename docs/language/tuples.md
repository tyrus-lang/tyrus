---
title: Tuples
description: Fixed-size tuple types, indexing, and destructuring.
---

# Tuples

<!-- @include: ../.fragments/language/collections/tuples.md -->

Tuples lower to native structs, not JavaScript arrays. Tuple indexes must be integer literals, so out-of-range access is a compile error.

A wildcard `_` in a destructuring position discards that element: it is still extracted and released like any other local, but declares no name the rest of the scope can read back, so a later `_` in the same pattern never collides with an earlier one. Reading `_` afterward is an ordinary undeclared-identifier error, the same as any other name that was never declared.
