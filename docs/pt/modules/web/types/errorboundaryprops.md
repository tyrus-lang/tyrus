---
title: Tipo ErrorBoundaryProps
description: Interface alternativa ou callback de recuperação de `<ErrorBoundary>`.
---

# ErrorBoundaryProps

Propriedades aceitas pelo componente de contenção de erros de runtime [`<ErrorBoundary>`](../error-boundary.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `fallback` | `unknown?` | Nó ou callback de contingência opcional `(err: WebError, reset: () => void) => VNode` renderizado quando uma subárvore falha. |



<!-- @include: ../../../../.fragments/modules/web/types/errorboundary.md -->
