---
title: Transiciones
description: Coordina transiciones reactivas de estado sin bloqueo e indicadores de espera en tyrus:web.
---

# Transiciones

`transition` y `startTransition` ejecutan los callbacks de inmediato y exponen un indicador reactivo de espera hasta que se resuelvan los valores devueltos. Aceptan resultados síncronos y Promises, propagan los rechazos al llamador y siguen tareas simultáneas de forma independiente. No posponen, priorizan, interrumpen ni programan el renderizado.

<SignatureBlock label="Firma">transition() -&gt; [() =&gt; boolean, (fn: () =&gt; unknown) =&gt; Promise&lt;void&gt;]&lt;br&gt;startTransition(fn: () =&gt; unknown) -&gt; Promise&lt;void&gt;</SignatureBlock>

## Uso

Utiliza `transition` para obtener una señal de espera junto con el activador de transición:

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

## Cómo Funciona

1. Invocar `startTransition(fn)` o el dispatcher devuelto por `transition()` llama a `fn` de inmediato.
2. El descriptor de espera permanece en `true` hasta que se resuelvan los valores o Promises devueltos; las tareas simultáneas lo mantienen activo hasta que todas terminen.
3. Ambas API devuelven `Promise<void>` y propagan los rechazos de los callbacks. Los callbacks síncronos también se resuelven de forma asíncrona mediante la normalización de la Promise, por lo que la espera puede durar demasiado poco para mostrarse. Esta API sigue el trabajo, pero no programa el renderizado.

## Referencia de la API

| Función | Firma | Descripción |
|---------|-------|-------------|
| `transition` | `() => [() => boolean, (fn: () => unknown) => Promise<void>]` | Devuelve una señal de espera con ámbito y un ejecutor que sigue tareas simultáneas. |
| `startTransition` | `(fn: () => unknown) => Promise<void>` | Sigue la ejecución del callback mediante una señal global de espera; no programa el renderizado. |
