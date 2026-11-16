---
title: Transições
description: Coordene transições reativas de estado sem bloqueio e indicadores de pendência em tyrus:web.
---

# Transições

`transition` e `startTransition` executam os callbacks imediatamente e expõem um indicador reativo de pendência. O runtime JavaScript acompanha um thenable retornado, mas a API tipada do Tyrus aceita apenas callbacks síncronos atualmente. Essas funções não adiam, priorizam, interrompem nem agendam a renderização.

<SignatureBlock label="Assinatura">transition() -&gt; [() =&gt; boolean, (fn: () =&gt; void) =&gt; void]&lt;br&gt;startTransition(fn: () =&gt; void) -&gt; void</SignatureBlock>

## Uso

Utilize `transition` para obter um sinal de pendência junto com o disparador de transição:

```tyrus
import { transition, signal, Show } from "tyrus:web";

export const NavigationTabs = () => {
    let [activeTab, setActiveTab] = signal<string>("overview");
    const [isPending, startTransition] = transition();

    const switchTab = (nextTab: string): void => {
        startTransition((): void => {
            setActiveTab(nextTab);
        });
    };

    return (
        <div class="tabs-container">
            <nav class="tab-bar">
                <button
                    class="tab-button"
                    onClick={() => switchTab("overview")}
                >
                    Overview
                </button>
                <button
                    class="tab-button"
                    onClick={() => switchTab("reports")}
                >
                    Reports
                </button>
            </nav>

            <Show when={isPending()}>
                <span class="transition-spinner">Updating view...</span>
            </Show>

            <section class="tab-content">
                <p>Current Tab: {activeTab}</p>
            </section>
        </div>
    );
};
```

## Como Funciona

1. Chamar `startTransition(fn)` ou o dispatcher retornado por `transition()` invoca `fn` imediatamente.
2. O acessor de pendência fica `true` até o valor ou thenable retornado ser concluído; tarefas sobrepostas mantêm o indicador ativo até todas terminarem.
3. Callbacks síncronos executam imediatamente e limpam a pendência em uma microtask, então o indicador pode durar pouco demais para ser exibido. A API Tyrus atual tipa os callbacks como síncronos; o acompanhamento de callbacks assíncronos ainda não faz parte do contrato público tipado. Esta API não agenda a renderização.

## Referência da API

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `transition` | `() => [() => boolean, (fn: () => void) => void]` | Retorna um sinal de pendência com escopo e um executor que acompanha a execução do callback síncrono. |
| `startTransition` | `(fn: () => void) => void` | Acompanha a execução do callback em um sinal global de pendência; não agenda a renderização. |
