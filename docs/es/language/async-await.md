---
title: Async y Await
description: Status actual a nivel de lenguaje de funciones async, expresiones await y Promise<T> en tyrus.
---

# Async y Await

tyrus ofrece funciones `async` ejecutables, expresiones `await`, valores nativos `Promise<T>` y manejo estructurado de rechazos.

## Status

- `async function f(): Promise<T>` es aceptado por el parser y el checker.
- `await value` exige que `value` sea `Promise<T>` y produce `T`.
- `Promise` está reservado para el tipo nativo de resultado async; imports, aliases o declaraciones de usuario llamadas `Promise` se rechazan con `promise-native-shadow`.
- Una función async puede retornar un payload `T` o una `Promise<T>` nativa. El retorno directo de Promise se adopta sin una suspensión adicional y preserva fulfillment, rechazo, cancelación y ownership del payload. El lint `no-unnecessary-await` ofrece un Quick Fix seguro para `return await promise` redundante. El Language Server también ofrece un Quick Fix para agregar `async` a la función non-async que contiene `await` cuando la edición es determinística.
- `Error` es el motivo público estable de rechazo y expone una `message` readonly; el checker rechaza valores arbitrarios como motivos.
- `AggregateError` expone una `message` estable y una lista ordenada readonly `errors: Error[]` para fallos agregados.
- `try`/`catch`/`finally` async maneja awaits rechazados y ejecuta `finally` exactamente una vez. Un `catch` puede contener suspensiones directas repetidas después de un lanzamiento síncrono o de un `try` suspendido. Un `finally` puede contener suspensiones directas repetidas después de un `try` suspendido directamente o de un `try` cuyo único `if` se suspende en una o ambas ramas. Un `finally` asíncrono exitoso conserva un rechazo pendiente, mientras que un rechazo del propio `finally` lo reemplaza.
- El Language Server muestra hover, completion y metadatos de signature para `Promise<T>`, `Error`, `AggregateError`, combinadores de Promise y continuaciones programadas.
- La generación de código admite funciones async nombradas que retornan `Promise<void>` o `Promise<T>` cuando `T` es un tipo de valor compatible, incluidos retornos explícitos con valor y delegación con `return await`.
- Una `async function main(): Promise<void>` sin parámetros puede suspenderse y reanudarse en múltiples expresiones `await` de nivel superior, con instrucciones comunes antes, entre y después de ellas.
- Un binding de nivel superior como `const value: T = await operation` transfiere el payload resuelto al frame async y lo deja disponible después de la reanudación.
- Una promise puede iniciarse primero y esperarse después (`const pending = load(); const value = await pending;`), una closure `async` guardada en un local puede suspenderse dentro de su propio cuerpo y capturar valores del ámbito externo, y una suspensión dentro de un bloque `try` puede descartarse, vincularse (`const value = await promise;`) o asignarse a un binding existente. Un único `if` puede suspenderse en una o ambas ramas. Cuando ambas se suspenden, cada rama puede descartar su valor esperado directo, vincularlo con un nombre local distinto y seguir usando ese binding o asignarlo al mismo binding existente; un discriminador en el frame reanuda solo la rama seleccionada antes de que ambos caminos converjan. Dentro de `try`, el rechazo lo maneja el `catch` local y `finally` se ejecuta una vez en cada camino.
- Un `switch` puede esperar su subject, expresiones de case compuestas arbitrariamente con una o más suspensiones y múltiples suspensiones directas entre sus cases y el `default`. Las expresiones de case conservan la evaluación de izquierda a derecha y el cortocircuito, se ejecutan secuencialmente y se detienen después de la primera coincidencia; el subject se consume una vez antes del dispatch y cada reanudación conserva bypass, bindings locales del case, fallthrough, `break`, rechazo y ownership de payloads compatibles. Un `switch` suspensivo puede aparecer directamente dentro de `if`, `while`, `do...while`, `for`, `for...of` o de un `try` cuyos handlers sean síncronos. Un `await` dentro de control de flujo adicional en el cuerpo de un case sigue siendo un error explícito `async-await-position-unsupported` hasta que exista lowering general de CFG.
- Un payload esperado se ensancha hacia un binding opcional: `const value: T? = await operation` guarda el payload resuelto como un opcional presente.
- Un `throw` que ningún `catch` de la propia función async maneja rechaza la `Promise` que la función retorna, y quien la llama lo observa mediante `await`. El rechazo lleva el `message` de un `Error` lanzado o el propio `string` lanzado. `throw await promise` sigue el mismo camino.
- Una condición de `if` puede ser un `await` directo o contener una suspensión anidada que se evalúa primero, como en `if ((await score()) > 0)`, antes de seleccionar y ejecutar exactamente una rama. Las condiciones de bucle admiten la misma suspensión directa o primera suspensión anidada. Un guard con cortocircuito puede preceder una suspensión de bucle, como en `while (active && await next(index) < limit)`: el guard se ejecuta antes de crear la dependencia en cada iteración, y un guard falso termina el bucle sin llamar ni esperar la dependencia. El payload de una condición anidada debe ser Copy porque la condición lo consume sin transferir ownership a un binding.
- Los parámetros obligatorios Copy, strings owned, handles nativos `Promise<T>`, parámetros opcionales con payloads Copy u owned compatibles, arrays con elementos Copy o string, arrays `rest` Copy o string, desestructuración de arrays Copy o string, desestructuración de objetos Copy, objetos compuestos recursivamente por campos Copy, string, arrays de strings u otros objetos compatibles y parámetros Copy con default o validación se conservan de forma segura en el frame asíncrono antes de la primera suspensión. Los boxes temporales de widening opcional y los campos anidados owned por la expresión se liberan después de que el callee clona el argumento en el frame.
- Los bindings locales con tipos de valor compatibles, incluidos números y booleanos, pueden atravesar suspensiones posteriores y conservar asignaciones. Las strings inmutables y mutables también pueden atravesar suspensiones cuando cada valor procede de un literal string o de un método de string que garantiza un nuevo buffer asignado. Los literales de array inmutables con elementos Copy o literales string, los resultados nuevos con elementos Copy de métodos de array no mutantes y los resultados owned de `string.split` se almacenan directamente en el frame y conservan la indexación tras la reanudación. Los arrays mutables con elementos Copy pueden reasignarse desde formas owned nuevas, y los arrays mutables de strings pueden alternar entre arrays de literales string y resultados owned de `string.split`. Los literales de objeto inmutables pueden atravesar una suspensión cuando todos los campos son obligatorios y contienen un valor Copy, un literal string o un array de literales string.
- Los payloads de Promise se transfieren una sola vez mediante `await`; las strings owned, los arrays Copy, los arrays de strings y los objetos compuestos recursivamente por campos compatibles reciben clone profundo cuando es necesario y cleanup tipado de runtime cuando se descartan sin consumo.
- Una Promise no puede descartarse como expresión aislada: `async-unused-promise` exige que el llamador espere, retorne o conserve la Promise para un `await` posterior explícito, evitando que el trabajo async sobreviva silenciosamente al límite del programa.
- Los frames asíncronos se inicializan con cero y usan callbacks de cleanup generados para dependencias retenidas, handles Promise, locals string owned, buffers owned de arrays Copy, cleanup profundo de elementos owned de `string.split`, parámetros string owned, almacenamiento opcional Copy y clone/drop profundo recursivo de parámetros de objeto compatibles. Los payloads de Promise usan destructores específicos generados por tipo para objetos anidados compatibles. Los slots de strings mutables llevan un bit de ownership para que la reasignación y la destrucción del frame liberen cada buffer owned exactamente una vez sin liberar literales estáticos. Los slots de arrays Copy mutables liberan el buffer anterior antes del reemplazo y liberan el buffer final durante la destrucción del frame. Los slots de arrays mutables de strings llevan un modo de cleanup para que los elementos estáticos reciban cleanup superficial del buffer y los elementos owned de `string.split` reciban cleanup profundo en cada reemplazo y en la destrucción final. Los locals de objeto compatibles mantienen estáticos los literales string y liberan una vez cada buffer de array de strings anidado.
- Las strings retornadas por funciones arbitrarias sin un contrato de ownership comprobado, las asignaciones awaited o compuestas a slots de strings mutables, los arrays retornados por funciones arbitrarias, las asignaciones de arrays Copy mutables sin un buffer nuevo comprobado, las asignaciones de arrays mutables de strings fuera de arrays de literales string o `string.split`, la mutación indexada o in-place de arrays mutables de strings, los métodos de string array con copia superficial, los locals de objeto mutables o con campos opcionales, los campos de objeto con valores owned dinámicos y otros valores sin ownership comprobado se rechazan semánticamente mediante `async-owned-local-unsupported`, con el rango primario en la declaración, información relacionada en la suspensión y ayuda accionable. Las closures async con captura usan el diagnóstico equivalente `async-unsupported-capture`. Las posiciones de suspensión anidadas o en control de flujo y las formas de parámetro no soportadas también usan diagnósticos estables del analyzer.

## Fundamentos de Promise <Badge type="tip" text="Completada" />

- [x] Los rechazos y cancelaciones se propagan mediante `await`.
- [x] `try`/`catch`/`finally` async conserva el error y ejecuta `finally` una vez.
- [x] `Error` nativo y `AggregateError` ordenado proporcionan motivos estables de rechazo.
- [x] Los payloads con ownership se transfieren una vez, y los payloads compatibles descartados reciben cleanup profundo.
- [x] Los arrays de payloads agregados conservan ownership sin copia superficial ni double-free.
- [x] Las entradas perdedoras de `race` y `any` permanecen retenidas de forma segura hasta su liquidación.
- [x] `all`, `allSettled`, `any` y `race` tienen reglas deterministas de ordenación.
- [x] Los thenables externos se rechazan con un diagnóstico estable.
- [x] Los callbacks de continuación se programan y nunca se ejecutan inline durante la liquidación.
- [x] Las continuaciones aplanan las Promises retornadas.
- [x] Las operaciones agregadas validan límites y overflow de asignación antes de reservar memoria.
- [x] Las pruebas de runtime cubren liquidación, rechazo, concurrencia, waiters, orden, cleanup, entradas vacías, descarte anticipado y ausencia de busy-wait.
- [x] El Language Server expone tipos compartidos, hover, completion, signature help, diagnósticos y Quick Fixes aplicables.
- [x] README, documentación localizada y ejemplo ejecutable están sincronizados.

## Ejemplo

<!-- @include: ../../.fragments/language/async-await/async-main.md -->

## Biblioteca Promise <Badge type="tip" text="Completada" />

La biblioteca pública nativa incluye `Promise.resolve`, `Promise.reject`, `Promise.all`, `Promise.race`, `Promise.allSettled`, `Promise.any`, `Promise.withResolvers`, `then`, `catch` y `finally`. Los argumentos de tipo genéricos son compatibles en llamadas de método cuando la inferencia no está disponible, como en `Promise.reject<i32>(error)` y `Promise.withResolvers<i32>()`.

<!-- @include: ../../.fragments/language/async-await/promise-library.md -->

### Diferencias intencionales

- Solo los valores nativos `Promise<T>` pueden esperarse; los thenables externos se rechazan con `async-external-thenable`.
- Los rechazos usan `Error` o `AggregateError` en lugar de valores arbitrarios.
- Las continuaciones se programan de forma asíncrona, pero tyrus no afirma el mismo orden de microtasks de JavaScript.
- La cancelación cooperativa está disponible mediante `cancel<T>(promise, reason)` de `tyrus:tasks`; `await` de nivel superior y la interoperabilidad con Node.js no forman parte de v0.1.0.
- La generación de código nativo acepta actualmente las categorías de payload async enumeradas en la sección de estado; los payloads con ownership no compatibles producen un error explícito de generación de código en lugar de un lowering inseguro.

## Status de Runtime

Async y await continúan experimentales hasta que la IR de continuaciones, el cleanup general de locals owned y los handlers HTTP asíncronos superen los gates de lanzamiento de v0.1.0. La liquidación de Promises está dirigida por callbacks, sin busy-wait. Las operaciones agregadas conservan el orden de entrada, retienen las entradas perdedoras hasta su liquidación, aplican límites de asignación verificados y usan la primera liquidación observada en carreras. Los callbacks de continuación se programan en lugar de ejecutarse inline, las Promises retornadas se aplanan y la biblioteca Promise completa de v0.1.0 es ejecutable.
