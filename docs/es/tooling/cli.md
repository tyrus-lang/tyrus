---
title: CLI
description: Interfaz de línea de comandos de tyrus para scaffold, check, build, run, formatter, linter e integración con editor.
---

# CLI

La CLI Tyrus compila, ejecuta, formatea, analiza y crea scaffolds de proyectos Tyrus.

## Crear un proyecto

<!-- @include: ../../.fragments/tooling/cli-create-project.md -->

Usa `--target` cuando ya sabes la forma del proyecto.

<!-- @include: ../../.fragments/tooling/cli-target-flags.md -->

Ejecuta `tyrus new` sin información suficiente para usar el flujo interactivo. La CLI pregunta el nombre del proyecto y el target, luego escribe la estructura del proyecto.

`tyrus new` también escribe `__tests__/` con una prueba que pasa, así que `tyrus test` informa un resultado desde la primera ejecución.

::: tip Proyectos API
`tyrus new --target api` crea estructura orientada a API y defaults de lint para capas route, controller, service y repository.
:::

## Comandos comunes

<!-- @include: ../../.fragments/tooling/cli-common-commands.md -->

## Comandos de proyecto

| Comando | Finalidad |
|---------|-----------|
| `tyrus new [name] [--target script\|cli\|api]` | Crea un nuevo proyecto, de forma interactiva cuando falta información. |
| `tyrus --init` | Agrega claves default ausentes en `tyrus.json` preservando valores existentes. |
| `tyrus info` | Imprime metadatos del proyecto. |
| `tyrus check` | Hace parse, type-check y borrow-check sin generar binario nativo. |
| `tyrus build [--release] [--rotate-seal-key] [--pgo-generate\|--pgo-use]` | Compila el proyecto. |
| `tyrus pgo-merge` | Fusiona los perfiles que una ejecución instrumentada escribió en un archivo. |
| `tyrus run [<path>] [--release] [--rotate-seal-key] [-- <args>...]` | Compila y ejecuta `src/main.tyr`, o el archivo especificado como entrada independiente; los argumentos después de `--` se pasan al programa. |
| `tyrus test [<path>] [--release] [--filter <text>] [--bail] [--ci] [--color <when>]` | Ejecuta todos los archivos `*.test.tyr` e informa los resultados. |

Pasa una ruta de fuente a `tyrus run` para ejecutar un archivo separado sin cambiar `src/main.tyr`. Esto es útil para experimentos rápidos y ejemplos que contienen statements de nivel superior:

```bash
tyrus run example.tyr
```

Sin una ruta, `tyrus run` sigue compilando y ejecutando `src/main.tyr`.

## Comandos de tooling

| Comando | Finalidad |
|---------|-----------|
| `tyrus fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formatea archivos fuente. |
| `tyrus lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reporta diagnósticos de lint. |
| `tyrus lsp` | Inicia el Language Server por stdio. |
| `tyrus repl` | Inicia la consola interactiva REPL. |

## Suites de prueba

Las suites se escriben con `describe`, `it` (o su alias `test`) y `expect` del módulo `tyrus:test`, en archivos `*.test.tyr`. `beforeAll`, `afterAll`, `beforeEach` y `afterEach` registran hooks; `beforeEach` y `afterEach` también se aplican a todas las suites anidadas. Las pruebas y las suites anidadas se ejecutan en el orden en que se escribieron.

<!-- @include: ../../.fragments/tooling/cli/test-suites.md -->

Todo matcher se puede invertir con `.not`, como en `expect(value).not.toBe(0)`. El valor pasado a `expect` se evalúa exactamente una vez. Un matcher que falla reprueba la prueba con un mensaje que nombra los valores comparados, como `expected 15 to be 10`.

| Matcher | Pasa cuando |
| --- | --- |
| `toBe(expected)`, `toEqual(expected)`, `toStrictEqual(expected)` | los valores son iguales: un escalar, un objeto campo a campo, o un array elemento a elemento, hasta el final |
| `toBeTruthy()`, `toBeFalsy()` | el valor es truthy o falsy |
| `toBeNull()`, `toBeUndefined()`, `toBeDefined()` | un valor opcional está ausente o presente |
| `toBeGreaterThan(n)`, `toBeGreaterThanOrEqual(n)` | el número es mayor que `n` (o igual a él) |
| `toBeLessThan(n)`, `toBeLessThanOrEqual(n)` | el número es menor que `n` (o igual a él) |
| `toBeCloseTo(n)` | el float está a lo sumo a `0.005` de `n` |
| `toHaveLength(n)` | la string o el array tiene longitud `n` |
| `toContain(value)` | la string contiene la substring, o el array contiene el elemento |
| `toMatch(text)` | la string contiene `text` |
| `toThrow()`, `toThrow(message)` | llamar a la función lanza (y la `string` lanzada es igual a `message`); la función debe declarar `throws` y no recibir argumentos |

`test.skip` y `describe.skip` mantienen una prueba o una suite registradas y listadas sin ejecutarlas, así que su cuerpo aún debe compilar. `test.only` y `describe.only` enfocan un archivo: cuando alguna prueba está enfocada, solo se ejecutan las pruebas enfocadas y el resto cuenta como omitidas, y `.skip` prevalece sobre `.only`. `test.todo(name)` lista una prueba que aún no se ha escrito. `it` acepta los mismos modificadores.

<!-- @include: ../../.fragments/tooling/cli/test-modifiers.md -->

Un archivo de prueba es cualquier archivo cuyo nombre termina en `.test.tyr`, esté donde esté en el proyecto. `__tests__/` es la carpeta convencional para ellos, pero no obligatoria: una prueba también puede estar junto al código que cubre. `tyrus test` encuentra todos los archivos de prueba, omitiendo `target/`, `node_modules/` y los directorios ocultos, compila cada uno en su propio binario y lo ejecuta en su propio proceso, así que un archivo que falla de forma abrupta no detiene a los demás, y una ejecución con más de un archivo termina con un resumen combinado. Pasa un archivo para ejecutar solo ese archivo, o un directorio para ejecutar los archivos de prueba que contiene.

Solo un archivo de prueba puede importar `tyrus:test`. El import se rechaza en cualquier otro lugar (`E0434`), incluso en un módulo auxiliar que una prueba importe, así que el runner que el módulo arma nunca llega a un binario de producción. `@test` tampoco es una forma de declarar pruebas, y se informa como un error que remite a los archivos `*.test.tyr`.

<!-- @include: ../../.fragments/tooling/cli/test-options.md -->

`--filter <text>` conserva solo las pruebas cuya ruta completa `suite > name` contiene `<text>`; las suites que quedan sin pruebas no ejecutan sus hooks. `--bail` se detiene en el primer fallo, aunque los hooks `afterAll` de la suite en ejecución siguen ejecutándose. `--ci` desactiva los colores, implica `--bail` y se niega a ejecutar un archivo que enfoca pruebas con `.only`. `--color` acepta `auto` (el valor predeterminado, según la terminal y `NO_COLOR`), `always` o `never`. `--jobs <n>` compila y ejecuta esa cantidad de archivos de prueba a la vez, con un valor predeterminado igual al número de procesadores; `--sequential` es `--jobs 1`, y `--bail` lo implica, ya que detenerse en el primer fallo significa poco cuando otros archivos ya se están ejecutando. La salida se agrupa por archivo y se imprime en orden de descubrimiento, sin importar en qué orden terminaron los procesos. `--watch` ejecuta las pruebas y vuelve a ejecutarlas cada vez que cambia un archivo `.tyr` del proyecto, redescubriendo los archivos, de modo que una prueba creada durante la observación se incluye; la salida de compilación se ignora, un guardado es una ronda, y `--ci` no puede combinarse con él.

Una prueba que falla imprime su mensaje debajo de su nombre, y el proceso termina con estado 1 cuando alguna prueba falla.

<!-- @include: ../../.fragments/tooling/cli/test-report.md -->

## Aserciones

Tres aserciones son nativas del lenguaje y funcionan en cualquier lugar, incluidos los archivos de prueba: `assert(condition, message?)`, `assertEqual(a, b)` para valores escalares y `assertThrows(fn)`, que lanza cuando `fn` retorna sin lanzar, con `assertThrows(fn, expectedMessage)` comparando también la `string` lanzada. Dentro de una prueba, una aserción que falla reprueba la prueba con su mensaje.

<!-- @include: ../../.fragments/tooling/cli/assertions.md -->

::: warning `assertThrows` exige un efecto declarado
La función debe declarar lo que lanza y no recibir argumentos. Una función sin cláusula `throws` se rechaza en tiempo de compilación: no habría tipo que capturar, y la aserción pasaría para una función que nunca puede lanzar.
:::

## Convenciones de salida

La salida normal del programa pertenece a stdout. La salida de compilador, linter, fallo de runtime, prompt y progreso pertenece a stderr para que los programas generados sigan siendo amigables con pipes.

::: details Ejemplo de CI
<!-- @include: ../../.fragments/tooling/cli-ci-example.md -->
:::

### Optimización guiada por perfil

El `-O3` adivina qué ramas se toman; un perfil lo sabe. Compilar contra uno deja que el optimizador junte los bloques calientes y aparte los fríos, un camino de error, una rama rara, que es lo único que el código fuente por sí solo no dice.

Son tres pasos, porque un perfil tiene que venir de una ejecución real:

<!-- @include: ../../.fragments/tooling/cli/pgo-workflow.md -->

La ganancia es de layout, así que aparece donde hay ramas que predecir y no donde hay cuentas que hacer: medido en **1,20x** en un bucle de validación con cinco ramas desiguales y caminos de error fríos, y **1,03x** en un bucle aritmético simple. Ambas flags exigen `--release`; un build instrumentado en `-O0` mide código que el optimizador nunca ve.

`llvm-profdata` tiene que venir del mismo toolchain que el driver del compilador, porque el perfil crudo lleva una versión de formato ligada a él. El correcto se encuentra automáticamente; `TYRUS_LLVM_PROFDATA` sobrescribe la elección.
