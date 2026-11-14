---
title: ErrorBoundary
description: Capture erros de runtime em subárvores de componentes e exiba fallback UI no tyrus:web.
---

# ErrorBoundary

`<ErrorBoundary>` captura exceções de tempo de execução e erros não tratados ocorridos durante a renderização de componentes filhos ou em efeitos reativos, exibindo uma interface de contingência amigável em vez de interromper toda a aplicação.

<SignatureBlock label="Assinatura">&lt;ErrorBoundary fallback={fallbackNode | ((err: WebError, reset: () =&gt; void) =&gt; VNode)}&gt;{children}&lt;/ErrorBoundary&gt;</SignatureBlock>

## Uso

Passe um elemento JSX ou uma função que recebe o erro e um callback de reinicialização para a propriedade `fallback`:

```tyrus
import { ErrorBoundary, WebError, VNode } from "tyrus:web";

export const SafeSection = (): VNode => {
    return (
        <ErrorBoundary
            fallback={(err: WebError, reset: () => void): VNode => (
                <div class="error-banner">
                    <p>Failed to render section: {err.message}</p>
                    <button class="btn btn-secondary" onClick={reset}>
                        Retry
                    </button>
                </div>
            )}
        >
            <ComplexWidget />
        </ErrorBoundary>
    );
};
```

## Recuperação de Erros

Quando uma falha ocorre:
1. O ErrorBoundary intercepta a exceção e isola a falha do restante da página.
2. A visão de `fallback` é renderizada no lugar da subárvore com erro.
3. Chamar a função `reset` zera o estado de erro e executa uma nova tentativa de renderização dos componentes filhos.

## Referência de Interface

Consulte [`ErrorBoundaryProps`](./types.md#errorboundaryprops) para detalhes completos da interface.
