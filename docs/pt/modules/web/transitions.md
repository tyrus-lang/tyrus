---
title: Transições
description: Acompanhe callbacks síncronos ou assíncronos e exponha indicadores de pendência em tyrus:web.
---

# Transições

`transition` e `startTransition` expõem um indicador reativo de pendência até os valores retornados serem concluídos. No navegador, adiam a chamada do callback por uma tarefa de timer para que o navegador possa processar trabalho pendente antes do callback. Aceitam resultados síncronos e Promises, propagam rejeições ao chamador e acompanham tarefas sobrepostas de forma independente. Não priorizam nem interrompem a execução do callback, e ceder a execução não garante que um frame seja pintado.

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

1. Chamar `startTransition(fn)` ou o dispatcher retornado por `transition()` define o acessor de pendência como `true` e agenda `fn` para a próxima tarefa de timer no navegador.
2. Se o owner ativo for descartado antes da chamada, o callback é ignorado, o timer é cancelado e a Promise retornada é concluída.
3. O callback executa com o owner, o limite de erro e o limite de Suspense capturados. Seu valor ou Promise retornado é aguardado; tarefas sobrepostas mantêm o estado pendente ativo até todo o trabalho chamado terminar.
4. Sem um `window` do navegador, o callback executa imediatamente, mantendo determinísticos os testes de runtime fora do browser. Nenhuma API prioriza ou interrompe o callback, e o navegador não tem garantia de pintar antes da chamada.

## Referência da API

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `transition` | `() => [() => boolean, (fn: () => unknown) => Promise<void>]` | Retorna um sinal de pendência com escopo e um executor que acompanha tarefas sobrepostas. |
| `startTransition` | `(fn: () => unknown) => Promise<void>` | Cede uma tarefa de timer do navegador antes do callback e acompanha trabalho simultâneo num sinal global; não prioriza nem interrompe a renderização. |
