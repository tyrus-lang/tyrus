---
title: Procesos
description: Inicia programas externos y transporta sus streams estándar progresivamente.
---

# Procesos

`tyrus:process` inicia un programa externo sin shell y expone sus descriptores estándar de entrada, salida y error como streams de bytes limitados.

## Importaciones

<!-- @include: ../../../.fragments/modules/process/api.md -->

`exec(command, args?)` no interpreta comillas, pipes, redirecciones ni otra sintaxis de shell. Pasa cada argumento como un elemento `string`.

## Elementos exportados

| Elemento | Firma | Finalidad |
| --- | --- | --- |
| [`exec`](./exec.md) | `(command: string, args?: string[]) => Result<ChildProcess, ProcessError>` | Inicia un programa sin shell. |
| [`ChildProcess`](./child-process.md) | `pid`, `stdin`, `stdout`, `stderr`, `wait()`, `kill()` | Controla un hijo y sus streams estándar. |
| [`ProcessError`](./errors.md) | `code: string, message: string` | Describe un fallo recuperable de proceso. |

## Ciclo de vida del hijo

`child.wait()` devuelve `Promise<Result<i32, ProcessError>>`. Un código de salida distinto de cero es un valor `Ok` normal, mientras que un fallo al esperar se devuelve como `Err`. `child.kill()` devuelve `Promise<Result<void, ProcessError>>`; tras una solicitud correcta, los streams de salida siguen legibles para drenar bytes ya aceptados.

`stdin.close()` envía EOF solo a la entrada estándar. `stdout` y `stderr` son valores independientes de `ReadableStream<u8[]>` y preservan todos los bytes, incluidos los bytes cero.

Liberar el último handle de `ChildProcess` termina y recolecta un hijo que sigue ejecutándose, por lo que un handle abandonado no deja un proceso huérfano ni zombi.

## Backpressure

Cada descriptor usa un buffer limitado de 256 KiB y produce chunks de como máximo 64 KiB. Un consumidor lento pausa la lectura de ese descriptor en vez de acumular la salida del proceso en memoria. Usa `pipeTo()` para reenviar bytes a un archivo u otro destino nativo.

## Errores

`ProcessError` tiene los campos estables `code` y `message` legible. `exec`, `wait()` y `kill()` lo devuelven en `Err` ante fallos recuperables al iniciar, esperar y terminar procesos. La salida en `stderr`, la salida parcial y un código distinto de cero no son valores `ProcessError`.

::: warning Disponibilidad en el playground
`tyrus:process` requiere acceso a procesos del sistema operativo y no está disponible en compilaciones sandboxed.
:::
