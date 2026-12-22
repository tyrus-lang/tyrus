---
title: Utilidades Reactivas
description: Agrupe y desrastree lecturas, cree owners, observe valores, conserve historial e instantáneas de señales y construya máquinas de estado y stores en tyrus:web.
---

# Utilidades Reactivas

Estas funciones se apoyan en [`signal`](./signal.md), [`computed`](./computed.md) y [`effect`](./effect.md). `createSignal`, `createMemo` y `createEffect` son otros nombres para esas tres.

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `batch` | `<T>(fn: () => T) => T` | Suprime notificaciones intermedias y aplica actualizaciones de señales en lote. |
| `untrack` | `<T>(fn: () => T) => T` | Ejecuta una función leyendo señales sin registrar dependencias en el ámbito reactivo que la invoca. |
| `createRoot` | `<T>(fn: (dispose: () => void, registerCleanup: (cleanup: () => void) => void) => T) => T` | Crea una raíz de computación aislada con descarte y registro de limpiezas asociadas al owner. |
| `setSignalValue` | `<T>(setter: (value: T) => void, value: T) => void` | Almacena directamente un valor que sea una función, sin interpretarlo como actualizador. |
| `createSignal` | `<T>(initial: T) => [Signal<T>, (value: T \| ((current: T) => T)) => void]` | Alias canonico para creacion de senal reactiva. |
| `createMemo` | `<T>(fn: () => T) => Signal<T>` | Alias canonico para senal computada derivada. |
| `createEffect` | `(fn: () => void \| (() => void)) => void` | Alias canonico para ejecucion de efecto reactivo. |
| `watch` | `<T>(accessor: () => T, callback: (current: T, prev: T) => void) => () => void` | Observa un computo reactivo y dispara un callback con valores anterior y actual. |
| `createPrevious` | `<T>(accessor: () => T) => () => T?` | Crea un descriptor de acceso reactivo que devuelve el valor anterior de una senal. |
| `createSignalHistory` | `<T>(initial: T, capacity?: i32) => [T, (val: T) => void, () => void, () => void, () => boolean, () => boolean]` | Proporciona seguimiento de estado con historial nativo de deshacer y rehacer para senales. |
| `serializeSignalSnapshot` | `() => string` | Serializa el estado de todas las senales reactivas registradas en cadena JSON. |
| `restoreSignalSnapshot` | `(snapshotJson: string) => void` | Restaura valores de senales reactivas desde una instantanea JSON previa de forma atomica. |
| `createMachine` | `(configJson: string) => (event: string) => string` | Crea una maquina de estados finitos declarativa con senales y transiciones. |
| `createSyncedStore` | `(key: string, initialJson: string, onSync: (data: string) => void) => (data: string) => void` | Se inicializa con el valor persistido o `initialJson`, sincroniza las actualizaciones mediante BroadcastChannel con el evento `storage` como alternativa y libera los listeners y canales asociados al owner al descartarlo. |
| `createContext` | `<T>(defaultValue: T) => [() => T, (value: T) => void]` | Crea un getter y setter reactivos para un valor, respaldados por una señal. No proporciona proveedores ni consumidores vinculados al árbol de componentes. |
| `createStore` | `<T>(initialValue: T) => [T, (value: T) => void]` | Crea un proxy reactivo para un objeto o array. Se rastrean las lecturas anidadas y las mutaciones anidadas notifican a las computaciones activas; el setter aplica una actualización superficial. |

## Contexto Reactivo y Stores

`createContext` devuelve un getter y setter reactivos para un único valor. Funciona como un par de señal y no crea un árbol de proveedores y consumidores. `createStore` acepta un objeto simple o array y devuelve un proxy envuelto en profundidad junto con un actualizador superficial por valor; los valores anidados que no sean objetos simples o arrays permanecen sin proxy. Las lecturas dentro de una computación activa se suscriben a la store, por lo que las asignaciones y eliminaciones en cualquier nivel de anidamiento notifican a esa computación. El seguimiento de la store usa actualmente una única versión compartida, así que una mutación puede volver a ejecutar computaciones que leen propiedades no relacionadas de la misma store.

```tyrus
import { createContext, createStore, effect } from "tyrus:web";

interface Settings {
    user: { name: string };
}

let [theme, setTheme] = createContext("light");
let [settings] = createStore<Settings>({ user: { name: "Ada" } });

effect((): void => {
    print(theme() + ": " + settings.user.name);
});

setTheme("dark");
settings.user.name = "Grace";
```
