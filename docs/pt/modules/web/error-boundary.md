---
title: ErrorBoundary
description: Capture erros de runtime em subárvores de componentes e exiba fallback UI no tyrus:web.
---

# ErrorBoundary

`<ErrorBoundary>` captura erros síncronos durante a renderização de componentes filhos, em efeitos reativos e em manipuladores de eventos, além de Promises rejeitadas retornadas diretamente por manipuladores de eventos e effects e por fetchers de `resource()` criados na subárvore filha. Boundaries aninhados isolam erros de suas próprias subárvores. Para essas falhas, exibe a interface de contingência. Erros representados por valores `Err`, incluindo falhas dos helpers HTTP, continuam sendo dados explícitos da aplicação e não ativam o boundary.

<SignatureBlock label="Assinatura">&lt;ErrorBoundary fallback={fallbackNode | ((err: WebError, reset: () =&gt; void) =&gt; VNode)}&gt;{children}&lt;/ErrorBoundary&gt;</SignatureBlock>

## Uso

Passe um elemento JSX ou uma função que recebe o erro e um callback de reinicialização para a propriedade `fallback`:

```tyrus
import { ErrorBoundary, WebError } from "tyrus:web";

const ComplexWidget = () => <section>Details</section>;

export const SafeSection = () => {
    return (
        <ErrorBoundary
            fallback={(err: WebError, reset: () => void) => (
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

O boundary captura uma Promise rejeitada retornada por um manipulador de eventos ou effect, mas não observa trabalho separado, como uma Promise iniciada e não retornada pelo manipulador, um callback de timer posterior ou callbacks de navegador sem relação com ele. Trate essas falhas explicitamente ou informe-as por uma Promise retornada. Quando captura uma falha, o `fallback` substitui a subárvore filha. Chamar `reset` limpa o erro e renderiza os filhos novamente, recriando a subárvore com falha. Valores `Err` não são lançados e devem ser tratados com `onfail` ou `match`.

## Referência de Interface

Consulte [`ErrorBoundaryProps`](./types.md#errorboundaryprops) para detalhes completos da interface.
