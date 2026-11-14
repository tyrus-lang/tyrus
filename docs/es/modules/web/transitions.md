---
title: Transiciones
description: Coordina transiciones reactivas de estado sin bloqueo e indicadores de espera en tyrus:web.
---

# Transiciones

Las transiciones permiten actualizar el estado de la aplicación sin bloquear la interfaz de usuario. Al posponer actualizaciones costosas o asíncronas, `useTransition` y `startTransition` mantienen la agilidad de la interfaz mientras exponen un indicador reactivo de espera.

<SignatureBlock label="Firma">useTransition() -&gt; [() =&gt; boolean, (fn: () =&gt; void) =&gt; void]&lt;br&gt;startTransition(fn: () =&gt; void) -&gt; void</SignatureBlock>

## Uso

Utiliza `useTransition` para obtener una señal de espera junto con el activador de transición:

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

## Cómo Funciona

1. Invocar `startTransition(fn)` ejecuta modificaciones de estado en un contexto pospuesto.
2. El descriptor de acceso `isPending` pasa a `true` de inmediato y permanece activo hasta completar la resolución o renderizado.
3. Al terminar, `isPending` regresa a `false`, ofreciendo retroalimentación visual sin congelar la pantalla.

## Referencia de la API

| Función | Firma | Descripción |
|---------|-------|-------------|
| `useTransition` | `() => [() => boolean, (fn: () => void) => void]` | Devuelve una señal de espera con ámbito y el activador de transición. |
| `startTransition` | `(fn: () => void) => void` | Marca globalmente las actualizaciones dentro de `fn` como transiciones de baja prioridad. |
