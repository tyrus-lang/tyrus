---
title: StreamError
description: Inspect recoverable failures from stream operations.
---

# StreamError

`StreamError` is the structured error type used by recoverable stream operations.

<SignatureBlock>interface StreamError { readonly code: string; readonly message: string }</SignatureBlock>

## Fields

| Field | Type | Purpose |
| --- | --- | --- |
| `code` | `string` | Stable identifier for programmatic handling. |
| `message` | `string` | Human-readable explanation. |

## Usage and errors

<!-- @include: ../../.fragments/modules/stream/errors.md -->

Use `throws StreamError` on an enclosing function when it forwards an operation that can reject with this error.
