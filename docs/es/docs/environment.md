---
title: Variables de Entorno
description: Archivos .env tipados, validación, diagnósticos, artefactos sealed y acceso mediante process.env.
---

# Variables de Entorno

Cuando `tyrus.json` define `security.envFile`, el compilador lee ese archivo `.env` y expone variables mediante `process.env` con tipos estáticos. El binario no embebe secrets. El compilador y el Language Server comparten el mismo análisis.

## Configuración

<!-- @include: ../../.fragments/docs/config.md -->

## .env Tipado

<!-- @include: ../../.fragments/docs/typed-env.md -->

El parser separa en el primer `=`, exige valor, elimina comillas opcionales, soporta interpolación `${VAR}`, ignora comentarios y líneas en blanco, acepta `export KEY=value` y trata `#` inline como parte del valor. Toda variable debe tener `@type`, raw o comentado como `# @type(...)` para compatibilidad con otros loaders de `.env`.

## Acceso

<!-- @include: ../../.fragments/docs/access.md -->

Member access y destructuring se tipan desde la declaración del `.env`. El acceso indexado como `process.env["PORT"]` se rechaza para que el compilador conserve garantías estáticas.

## Argumentos de Línea de Comandos

`process.argv` son los argumentos del proceso como un `string[]`. Un programa Tyrus es el propio ejecutable, así que el índice `0` es la ruta del propio programa y los argumentos del usuario empiezan en el índice `1`.

<!-- @include: ../../.fragments/docs/environment/argv.md -->

Ejecútalo con `tyrus run -- tyrus`; los argumentos después de `--` van al programa, no al compilador. Leer un argumento que puede no existir sigue siendo explícito, porque `at()` devuelve `string?`.

::: warning El índice 0 es el programa, no un intérprete
Un binario compilado no tiene un intérprete delante, así que el primer argumento del usuario está en el índice `1`. El código portado desde un runtime donde el índice `0` es el intérprete y el índice `1` es el script necesita `slice(1)` aquí, no `slice(2)`.
:::

## Información del Proceso

`process.pid` y `process.ppid` son el PID del proceso actual y el PID de su padre, ambos `u32`. `process.cwd()` devuelve el directorio de trabajo actual como `string`. `process.uptime()` devuelve cuántos milisegundos lleva ejecutándose el proceso, como `u64`. `process.memoryUsage()` devuelve un `MemoryInfo` con el tamaño residente del proceso en bytes (`rss: u64`) — tyrus compila a código nativo y asigna memoria directamente a través del asignador de libc, así que no existe un heap gestionado aparte para reportar como lo hace Node sobre V8. `process.cpuUsage()` devuelve un `CpuUsage` con el tiempo de CPU de usuario/sistema acumulado en microsegundos desde que el proceso inició (`user: u64`, `system: u64`), igual que el `process.cpuUsage()` real de Node en lugar de un porcentaje instantáneo; en objetivos no-Unix devuelve `{ user: 0, system: 0 }`.

<!-- @include: ../../.fragments/docs/environment/process-info.md -->

`process.exit(code)` finaliza el programa inmediatamente con un código de salida explícito (un `i32`); su tipo es `never`, así que las sentencias después de él son inalcanzables. Un programa que retorna normalmente sale con `0`.

## Diagnósticos

Diagnósticos comunes incluyen `env-missing-type`, `env-missing-value`, `env-unknown-type`, `env-undefined-reference`, `env-cyclic-reference`, `env-export-raw-decorator`, `env-index-access`, `env-syntax`, `env-duplicate-variable`, `env-value-invalid`, `env-undeclared-variable`, `env-not-configured`, `env-invalid-process-use` y `env-file-missing`.

Un diagnóstico de `.env` nunca imprime el valor que rechaza. Nombra la variable y la regla que falló, y su code frame muestra el valor como `<redacted>` — y no una máscara del mismo ancho, que aún publicaría cuántos caracteres tiene el secreto. Un build que falla escribe sus diagnósticos directamente en un log de CI, y el code frame imprime la línea a la que apunta, así que un mensaje cuidadoso por sí solo no bastaría.

## Resolución en Runtime

Los valores en runtime se resuelven en este orden: el entorno real del proceso gana, y el archivo `.env` es fallback. La inicialización valida presencia, `@type` y Validator Decorations compatibles antes de ejecutar código de usuario. Los fallos imprimen en stderr y terminan con status distinto de cero.

## Variables Reservadas

`TYRUS_WORKER_THREADS` la lee el propio runtime, no tu programa. Define cuántos hilos de trabajo puede usar el runtime asíncrono y sobrescribe `runtime.workerThreads` de `tyrus.json` — un deploy puede encoger un programa para la máquina en la que aterrizó sin recompilarlo. Cuando ninguna de las dos está definida, el runtime usa un worker por CPU lógica.

Un valor que no sea un entero positivo se ignora con una advertencia en stderr en lugar de ser fatal, y una cuenta muy por encima del número detectado de CPUs lógicas se respeta, pero también se reporta, ya que sobrecargar la máquina es ocasionalmente deliberado.

`TYRUS_REPORT_PENDING_TASKS=1` le pide al runtime que reporte, en stderr, cuántas tareas asíncronas seguían pendientes cuando `main` terminó. Viene apagada porque un programa correcto puede terminar con tareas pendientes a propósito; actívala cuando una tarea parezca no haber corrido nada.

## Env Sealed

Define `security.envSealed` como `true` para cifrar la fuente del env en `target/.env.sealed` con `age`. El binario generado pasa a exigir `.env.sealed` junto al ejecutable y rechaza fingerprints o claves incompatibles. Usa `tyrus build --rotate-seal-key` para generar un nuevo par de claves y reseal.

## .env.example

Tyrus mantiene automáticamente un espejo seguro `<envFile>.example` junto al archivo de env. Cada vez que agregas, eliminas o renombras una variable en `.env`, Tyrus refleja el cambio en `.env.example` — preservando orden y decorators mientras limpia valores después de `=`. Este archivo está pensado para commit para que el equipo sepa qué variables son necesarias sin exponer sus valores.
