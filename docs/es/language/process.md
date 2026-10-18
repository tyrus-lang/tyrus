---
title: APIs de Proceso
description: Argumentos de línea de comandos e información sobre el proceso Tyrus actual.
---

# APIs de Proceso

Tyrus expone los argumentos de línea de comandos y la información del proceso mediante el namespace `process`.

## Argumentos de Línea de Comandos

`process.argv` son los argumentos del proceso como un `string[]`. Un programa Tyrus es el propio ejecutable, así que el índice `0` es la ruta del propio programa y los argumentos del usuario empiezan en el índice `1`.

<!-- @include: ../../.fragments/docs/environment/argv.md -->

Ejecútalo con `tyrus run -- tyrus`; los argumentos después de `--` van al programa, no al compilador. Leer un argumento que puede no existir sigue siendo explícito, porque `at()` devuelve `string?`.

::: warning El índice 0 es el programa, no un intérprete
Un binario compilado no tiene un intérprete delante, así que el primer argumento del usuario está en el índice `1`. El código portado desde un runtime donde el índice `0` es el intérprete y el índice `1` es el script necesita `slice(1)` aquí, no `slice(2)`.
:::

## Información del Proceso

`process.pid` y `process.ppid` son el PID del proceso actual y el PID de su padre, ambos `u32`. `process.cwd()` devuelve el directorio de trabajo actual como `string`. `process.uptime()` devuelve cuántos milisegundos lleva ejecutándose el proceso, como `u64`. `process.memoryUsage()` devuelve un `MemoryInfo` con el tamaño residente del proceso en bytes (`rss: u64`), tyrus compila a código nativo y asigna memoria directamente a través del asignador de libc, así que no existe un heap gestionado aparte para reportar como lo hace Node sobre V8. `process.cpuUsage()` devuelve un `CpuUsage` con el tiempo de CPU de usuario/sistema acumulado en microsegundos desde que el proceso inició (`user: u64`, `system: u64`), igual que el `process.cpuUsage()` real de Node en lugar de un porcentaje instantáneo; en objetivos no-Unix devuelve `{ user: 0, system: 0 }`.

<!-- @include: ../../.fragments/docs/environment/process-info.md -->

`process.exit(code)` finaliza el programa inmediatamente con un código de salida explícito (un `i32`); su tipo es `never`, así que las sentencias después de él son inalcanzables. Un programa que retorna normalmente sale con `0`.
