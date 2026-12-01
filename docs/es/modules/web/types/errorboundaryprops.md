---
title: Tipo ErrorBoundaryProps
description: Interfaz alternativa o callback de recuperación de `<ErrorBoundary>`.
---

# ErrorBoundaryProps

Propiedades aceptadas por el componente de contención de errores en tiempo de ejecución [`<ErrorBoundary>`](../error-boundary.md):

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `fallback` | `unknown?` | Nodo o callback de contingencia opcional `(err: WebError, reset: () => void) => VNode` renderizado cuando un subárbol falla. |



<!-- @include: ../../../../.fragments/modules/web/types/errorboundary.md -->
