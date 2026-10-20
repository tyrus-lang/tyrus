---
title: Procesos
description: Inicia programas externos y transporta sus streams estándar progresivamente.
---

# Procesos

`tyrus:process` inicia un programa externo sin shell y expone sus descriptores estándar de entrada, salida y error como streams de bytes limitados.

## Importaciones

<!-- @include: ../../../.fragments/modules/process/api.md -->

`exec(command, args?)` no interpreta comillas, pipes, redirecciones ni otra sintaxis de shell. Pasa cada argumento como un elemento `string`.

## Proceso Actual

El namespace ambiente `process` expone los argumentos de línea de comandos e información sobre el proceso Tyrus en ejecución.

`process.argv` son los argumentos del proceso como un `string[]`. Un programa Tyrus es el propio ejecutable, así que el índice `0` es la ruta del propio programa y los argumentos del usuario empiezan en el índice `1`.

<!-- @include: ../../../.fragments/docs/environment/argv.md -->

Ejecútalo con `tyrus run -- tyrus`; los argumentos después de `--` van al programa, no al compilador. Leer un argumento que puede no existir sigue siendo explícito, porque `at()` devuelve `string?`.

::: warning El índice 0 es el programa, no un intérprete
Un binario compilado no tiene un intérprete delante, así que el primer argumento del usuario está en el índice `1`. El código portado desde un runtime donde el índice `0` es el intérprete y el índice `1` es el script necesita `slice(1)` aquí, no `slice(2)`.
:::

`process.pid` y `process.ppid` son el PID del proceso actual y el PID de su padre, ambos `u32`. `process.cwd()` devuelve el directorio de trabajo actual como `string`. `process.uptime()` devuelve cuántos milisegundos lleva ejecutándose el proceso, como `u64`. `process.memoryUsage()` devuelve un `MemoryInfo` con el tamaño residente del proceso en bytes (`rss: u64`), tyrus compila a código nativo y asigna memoria mediante el asignador de libc, sin un heap gestionado separado. `process.cpuUsage()` devuelve un `CpuUsage` con el tiempo de CPU de usuario/sistema acumulado en microsegundos desde que el proceso inició (`user: u64`, `system: u64`), como tiempo acumulado, en lugar de un porcentaje instantáneo; en objetivos no-Unix devuelve `{ user: 0, system: 0 }`.

<!-- @include: ../../../.fragments/docs/environment/process-info.md -->

`process.exit(code)` finaliza el programa inmediatamente con un código de salida explícito (un `i32`); su tipo es `never`, así que las sentencias después de él son inalcanzables. Un programa que retorna normalmente sale con `0`.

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
