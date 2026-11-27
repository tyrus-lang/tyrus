---
title: Type ErrorBoundaryProps
description: Fallback UI or recovery callback for `<ErrorBoundary>`.
---

# ErrorBoundaryProps

Properties accepted by the runtime error containment component [`<ErrorBoundary>`](../error-boundary.md):

| Field | Type | Description |
|-------|------|-------------|
| `fallback` | `unknown?` | Optional node or recovery callback `(err: WebError, reset: () => void) => VNode` rendered when children throw an error. |



<!-- @include: ../../../.fragments/modules/web/types/errorboundary.md -->
