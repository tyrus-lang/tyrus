---
title: Playground
description: Escriba, compile y ejecute código tyrus directamente en el navegador.
---

# Playground

El Tyrus Playground es un editor web para escribir, compilar y ejecutar código tyrus sin necesidad de instalar nada localmente. Compila tu código a WebAssembly en el servidor y lo ejecuta en un Web Worker con sandbox en el navegador.

## Acceso

Abre [playground.tyruslang.org](https://playground.tyruslang.org) en cualquier navegador moderno.

## Funcionalidades

- **Monaco Editor** con resaltado de sintaxis personalizado para Tyrus.
- **Temas oscuro y claro** mediante el botón de alternancia.
- **Ejemplos precargados** (Hello World, Fibonacci, Match, Loops, Const, Enums).
- **Ctrl+Enter** para compilar y ejecutar.
- **Panel de salida** que muestra stdout, stderr y errores de compilación.
- **Enlaces de compartición** mediante URLs cortas (`/s/{shortId}`).

## Cómo Funciona

1. Escribes código en el editor.
2. Hacer clic en **Run** envía el código al backend.
3. El backend lo compila a WebAssembly usando `tyrus build --compile-target wasm`.
4. El binario WASM se carga en un Web Worker con sandbox.
5. El Worker ejecuta el código y captura stdout/stderr.
6. La salida se muestra en el panel de salida.

## Limitaciones

- El código está limitado a 8 KB.
- La ejecución está limitada a 5 segundos.
- La memoria WASM está limitada a 8 MB.
- Los módulos de sistema de archivos, red y SO no están disponibles en el sandbox.
- La compilación tiene un límite de 5 solicitudes por minuto por IP.
