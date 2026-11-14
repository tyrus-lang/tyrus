---
title: Transições
description: Coordene transições reativas de estado sem bloqueio e indicadores de pendência em tyrus:web.
---

# Transições

Transições permitem atualizar o estado da aplicação sem bloquear a interface com o usuário. Ao adiar atualizações custosas ou assíncronas, `useTransition` e `startTransition` mantêm a resposta da interface ágil enquanto expõem um indicador reativo de pendência.

<SignatureBlock label="Assinatura">useTransition() -&gt; [() =&gt; boolean, (fn: () =&gt; void) =&gt; void]&lt;br&gt;startTransition(fn: () =&gt; void) -&gt; void</SignatureBlock>

## Uso

Utilize `useTransition` para obter um sinal de pendência junto com o disparador de transição:

```tyrus
import { useTransition, signal, Show, VNode } from "tyrus:web";

export const NavigationTabs = (): VNode => {
    let [activeTab, setActiveTab] = signal<string>("overview");
    const [isPending, startTransition] = useTransition();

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

1. Chamar `startTransition(fn)` executa alterações de estado em um contexto adiado.
2. O acessor `isPending` torna-se `true` imediatamente e permanece ativo até a resolução das promessas ou da renderização.
3. Ao finalizar, `isPending` retorna a `false`, fornecendo retorno visual sem congelar a interface.

## Referência da API

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `useTransition` | `() => [() => boolean, (fn: () => void) => void]` | Retorna um sinal de pendência com escopo e o disparador de transição. |
| `startTransition` | `(fn: () => void) => void` | Marca globalmente atualizações dentro de `fn` como transições de baixa prioridade. |
