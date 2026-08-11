---
title: Evaluación en Tiempo de Compilación
description: Evalúa expresiones deterministas y construye constantes durante la compilación con comptime.
---

# Evaluación en Tiempo de Compilación

`comptime(expresión)` evalúa una expresión determinista durante la compilación y reemplaza el wrapper por un literal común en el programa generado. Puede evaluar literals directamente o llamar una `comptime function` o arrow `comptime const` explícitamente elegible. La misma función cualificada sigue pudiendo llamarse normalmente en runtime.

## Precalcula una Política de Retry

Un servicio puede preparar su secuencia de retry durante la compilación en vez de reconstruirla al iniciar o después de cada solicitud fallida. Este ejemplo genera retrasos de backoff exponencial con límite, captura el nombre constante del servicio en una arrow de compilación y materializa la política completa como un record común en el programa.

<!-- @include: ../../.fragments/language/comptime/retry-policy.md -->

El loop y las mutaciones intermedias se ejecutan solo en el compilador. En runtime, `retryPolicy` ya equivale a `{ service: "payments-api", delaysMs: [250, 500, 1000, 2000, 4000, 8000] }`. Llamar `buildRetryDelays(...)` fuera de `comptime(...)` sigue siendo válido y se ejecuta normalmente en runtime.

## Funciones Elegibles

El destino de una llamada en tiempo de compilación debe usar `comptime function nombre(...)` o `comptime const nombre = (...) => ...`. El código elegible puede usar bindings locales, condicionales, loops, recursión, `break`, `continue`, arrays, tuples, records, enums y aritmética determinista. No puede leer estado externo mutable, llamar una función común o nativa, realizar I/O, usar tiempo o aleatoriedad, lanzar o capturar errores, usar `async`/`await` ni crear un valor con identidad de runtime. Una arrow de compilación solo puede capturar constantes que también puedan evaluarse durante la compilación.

## Valores y Límites

Los resultados de compilación pueden ser booleans, enteros, valores de punto flotante compatibles, decimals, chars, strings, `void`, arrays, tuples, records y enums cuyo contenido también sea un valor de compilación. Closures, valores de función, referencias, promises, regexes, `Map`, `Set` y recursos nativos se rechazan. Cada wrapper tiene límites deterministas de 1.000.000 de pasos de evaluación, 256 llamadas anidadas, 65.536 elementos estructurales y 16 MiB de valores temporales y materializados.

## Feedback en el Editor

Pasa el cursor sobre la keyword `comptime` para ver el tipo evaluado y un resumen limitado del valor. Los fallos señalan su causa exacta e incluyen el wrapper y el rastro de llamadas como información relacionada. Cuando una expresión es válida en runtime pero no es elegible para evaluación durante la compilación, el editor puede eliminar el wrapper con el Quick Fix `Evaluate this expression at runtime`.
