---
title: Transiciones
description: Coordina transiciones reactivas de estado sin bloqueo e indicadores de espera en tyrus:web.
---

# Transiciones

`transition` y `startTransition` ejecutan los callbacks de inmediato y exponen un indicador reactivo de espera. El runtime de JavaScript sigue un thenable devuelto, pero la API tipada de Tyrus actualmente solo acepta callbacks síncronos. Estas funciones no posponen, priorizan, interrumpen ni programan el renderizado.

<SignatureBlock label="Firma">transition() -&gt; [() =&gt; boolean, (fn: () =&gt; void) =&gt; void]&lt;br&gt;startTransition(fn: () =&gt; void) -&gt; void</SignatureBlock>

## Uso

Utiliza `transition` para obtener una señal de espera junto con el activador de transición:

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

## Cómo Funciona

1. Invocar `startTransition(fn)` o el dispatcher devuelto por `transition()` llama a `fn` de inmediato.
2. El descriptor de espera permanece en `true` hasta que se resuelva el valor o thenable devuelto; las tareas simultáneas lo mantienen activo hasta que todas terminen.
3. Los callbacks síncronos se ejecutan de inmediato y limpian la espera en una microtarea, por lo que el indicador puede durar demasiado poco para mostrarse. La API actual de Tyrus tipa los callbacks como síncronos; el seguimiento de callbacks asíncronos aún no forma parte del contrato público tipado. Esta API no programa el renderizado.

## Referencia de la API

| Función | Firma | Descripción |
|---------|-------|-------------|
| `transition` | `() => [() => boolean, (fn: () => void) => void]` | Devuelve una señal de espera con ámbito y un ejecutor que sigue la ejecución del callback síncrono. |
| `startTransition` | `(fn: () => void) => void` | Sigue la ejecución del callback mediante una señal global de espera; no programa el renderizado. |
