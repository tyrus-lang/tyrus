---
title: Transições
description: Acompanhe callbacks síncronos ou assíncronos e exponha indicadores de pendência em tyrus:web.
---

# Transições

`transition` e `startTransition` executam os callbacks imediatamente e expõem um indicador reativo de pendência até os valores retornados serem concluídos. Aceitam resultados síncronos e Promises, propagam rejeições ao chamador e acompanham tarefas sobrepostas de forma independente. Não adiam, priorizam, interrompem nem agendam a renderização.

<SignatureBlock label="Assinatura">transition() -&gt; [() =&gt; boolean, (fn: () =&gt; unknown) =&gt; Promise&lt;void&gt;]&lt;br&gt;startTransition(fn: () =&gt; unknown) -&gt; Promise&lt;void&gt;</SignatureBlock>

## Uso

Utilize `transition` para obter um sinal de pendência junto com um executor de callbacks:

```tyrus
import { transition, signal, Show } from "tyrus:web";

export const NavigationTabs = () => {
    let [activeTab, setActiveTab] = signal<string>("overview");
    const [isPending, startTransition] = transition();

    const switchTab = (nextTab: string): Promise<void> => {
        return startTransition((): void => {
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
2. O acessor de pendência fica `true` até os valores ou Promises retornados serem concluídos; tarefas sobrepostas mantêm o indicador ativo até todas terminarem.
3. As duas APIs retornam `Promise<void>` e propagam rejeições dos callbacks. Callbacks síncronos também são concluídos de forma assíncrona pela normalização da Promise, então o indicador pode durar pouco demais para ser exibido. Esta API acompanha trabalho, mas não agenda a renderização.

## Referência da API

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `transition` | `() => [() => boolean, (fn: () => unknown) => Promise<void>]` | Retorna um sinal de pendência com escopo e um executor que acompanha tarefas sobrepostas. |
| `startTransition` | `(fn: () => unknown) => Promise<void>` | Acompanha a execução do callback em um sinal global de pendência; não agenda a renderização. |
