---
title: Transiciones
description: Sigue callbacks síncronos o asíncronos y expone indicadores de espera en tyrus:web.
---

# Transiciones

`transition` y `startTransition` exponen un indicador reactivo de espera hasta que se resuelvan los valores devueltos. En el navegador, aplazan la invocación del callback hasta la siguiente tarea de timer para que el navegador pueda procesar trabajo pendiente antes del callback. Aceptan resultados síncronos y Promises, propagan los rechazos al llamador y siguen tareas simultáneas de forma independiente. No priorizan ni interrumpen la ejecución del callback, y ceder la ejecución no garantiza que se pinte un frame.

<SignatureBlock label="Firma">transition() -&gt; [() =&gt; boolean, (fn: () =&gt; unknown) =&gt; Promise&lt;void&gt;]&lt;br&gt;startTransition(fn: () =&gt; unknown) -&gt; Promise&lt;void&gt;</SignatureBlock>

## Uso

Utiliza `transition` para obtener una señal de espera junto con un ejecutor de callbacks:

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

1. Invocar `startTransition(fn)` o el dispatcher devuelto por `transition()` establece el indicador de espera en `true` y programa `fn` para la siguiente tarea de timer en el navegador.
2. Si se descarta el owner activo antes de la invocación, se omite el callback, se cancela el timer y se resuelve la Promise devuelta.
3. El callback se ejecuta con el owner, el límite de error y el límite Suspense capturados. Se espera su valor o Promise devuelto; las tareas simultáneas mantienen el estado de espera activo hasta que termine todo el trabajo invocado.
4. Sin un `window` del navegador, el callback se ejecuta de inmediato, lo que mantiene deterministas las pruebas de runtime fuera del browser. Ninguna API prioriza ni interrumpe el callback, y el navegador no tiene garantía de pintar antes de la invocación.

## Referencia de la API

| Función | Firma | Descripción |
|---------|-------|-------------|
| `transition` | `() => [() => boolean, (fn: () => unknown) => Promise<void>]` | Devuelve una señal de espera con ámbito y un ejecutor que sigue tareas simultáneas. |
| `startTransition` | `(fn: () => unknown) => Promise<void>` | Cede una tarea de timer del navegador antes de ejecutar el callback y sigue el trabajo simultáneo mediante una señal global; no prioriza ni interrumpe el renderizado. |
