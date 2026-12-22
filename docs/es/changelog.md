---
title: Changelog
description: Notas de release para cambios de lenguaje, compilador, runtime, tooling y documentación de tyrus.
---

# Changelog

## v0.2.1

Una versión de correcciones. Corrige errores de memoria en los programas compilados, ejecuta el lenguaje completo en el navegador, hace que el formateador conserve el significado de lo que formatea y señala cada error en el lugar que lo causa. Algunos programas que antes compilaban ahora se rechazan porque eran incorrectos en ejecución: lee la primera lista antes de actualizar.

### Cambios que pueden requerir ediciones

- `fetch`, `fetch.get` y los demás verbos, y `fetch.stream` devuelven `Promise<Result<T, HttpError>>` en lugar de lanzar. Lee la respuesta con `match`, `onfail` o `await fetch(url)?`.
- Modificar una colección mientras está prestada o la recorre un `for...of` se rechaza (`E0506`).
- Una closure que vive más que su función trabaja sobre su propia copia, así que asignar a una variable capturada dentro de ella se rechaza (`E0436`). Los callbacks de `forEach` y las closures locales pueden escribir en variables externas.
- Escribir en un `Map` o `Set` que una función `async` recibió o capturó se rechaza (`E0384`), ya que tiene una copia.
- Los brazos de `match` con un literal ya no cuentan como cobertura del tipo completo, y un patrón que nombra un enum, variante o campo desconocido se rechaza.
- `===` entre enums cuyas variantes guardan valores se rechaza: usa `match`.
- Una función o una promise cuyo tipo guarda los valores de otra forma ya no se acepta en lugar de otra (`E0308`).
- Las funciones cuyos `return` no coinciden, o que devuelven un objeto literal sin tipo declarado, necesitan un tipo de retorno explícito (`E0283`).
- Una interfaz o un enum que se contiene a sí mismo por valor se rechaza (`E3321`).
- `print` y las plantillas rechazan lo que no saben escribir, como funciones, en lugar de imprimir un texto vacío. Las cadenas dentro de un valor impreso se escapan.
- Un proyecto web no genera binario nativo, rechaza los módulos que solo existen en nativo (`E3318`) y rechaza `decimal` (`E3319`).
- `<<` y `>>` tienen mayor precedencia que las comparaciones.
- `tyrus check` rechaza dos rutas con el mismo método y la misma ruta.
- Las opciones de línea de comandos desconocidas se rechazan, y `tyrus fmt` termina con estado 1 cuando no puede leer un archivo.
- `const` protege los arrays a cualquier profundidad: `grid[0].push(1)` en una variable `const` se rechaza (`E0384`).
- Un objeto literal lanzado sin capturarse ni declararse con `throws` se rechaza (`E3011`), como ya ocurría con los errores de tipo con nombre.
- Guardar el resultado de una llamada que devuelve `void`, o usar `void` como tipo de un valor, se rechaza (`E3325`).
- Los diagnósticos tienen códigos solo en la forma `E####`.

### Lenguaje

- Una condición estrecha todo lo que comprueba: opcionales, uniones, valores `Result` y el campo literal de una unión de interfaces, a través de `&&`, `||` y `!`, en ternarios y en el cuerpo de `while` y `for`. Una rama que siempre sale estrecha el resto del bloque.
- Asignar dentro de una rama estrechada puede volver a dar a la variable cualquier valor de su tipo declarado.
- `match` puede dar su valor a una declaración: `const x = match (value) { ... };`.
- Los patrones comparan todo tipo de literal por valor, aceptan números negativos, alcanzan los campos de un objeto dentro de un payload y ejecutan la guarda solo donde el patrón coincide.
- Los elementos se pueden asignar a cualquier profundidad, también con operadores compuestos: `rows[0].cells[1] += 7`.
- `===` compara opcionales y uniones con un valor simple.
- `a ?? b` acepta una alternativa que también puede estar ausente, así que `a ?? b ?? "none"` funciona.
- Un campo que algunas variantes de una unión pueden omitir se lee como `T?`, y un campo con el mismo tipo en todas las variantes se puede asignar sin establecer la variante.
- Las closures capturan a través de las closures que las rodean, a cualquier profundidad.
- Las arrow functions locales tienen parámetros por defecto, y los parámetros de los callbacks se infieren de la llamada.
- `(x?: T) => R` conserva su parámetro opcional, y `T?[]` es un array de opcionales.
- Los tipos y las variantes de enum se pueden nombrar mediante `import * as name`.
- Los literales de array anidados se infieren, y las plantillas se pueden anidar dentro de `${...}`.
- `Ok` y `Err` aceptan cualquier valor asignable al tipo declarado.
- Se aceptan cadenas largas de operadores y de `else if`, y el límite de anidamiento se señala donde se alcanza (`E3320`).
- `@optional` y `@notNull` se aceptan en campos escritos con `?`.
- Un `loop` sin `break valor;` usado como valor pide el `break valor;` que le da uno.

### Programas compilados

- Las closures, los enums con valores, los opcionales, las uniones, `Map` y `Set` son dueños de lo que guardan. Esto elimina muchas liberaciones dobles, lecturas de memoria liberada y fugas, entre ellas las de valores guardados en un `Map`, funciones conservadas en campos y arrays, valores sacados de un `Result` y listas modificadas en su lugar.
- Escribir a través de un parámetro `&mut` alcanza la variable de quien llama.
- Un valor guardado como un tipo más amplio, como `i32[]` en `(i32?)[]`, o como una interfaz con los campos en otro orden, se reconstruye en lugar de leerse con el formato equivocado.
- `match` sobre un enum sin valores entra en el brazo correcto.
- `finally`, `defer`, `break` y `continue` mantienen correctos el valor devuelto y los manejadores de error.
- Los argumentos dados a `joinAll`, `race`, `connectWebSocket` y `fetch` se liberan una sola vez.
- El cursor `after` pasado a `findMany` sigue siendo utilizable después de la llamada.
- Un `catch` abandonado por `return`, `break`, `continue` o `throw` dentro de un bloque anidado libera el error que capturó, y lo mismo vale para una función `async` que lo relanza.
- Las colecciones de `tyrus:algorithm` y los routers pasan de un dueño al siguiente por `return` y asignación, y pueden mantenerse durante un `await`.
- Los tipos sin nombre que solo difieren en sus campos ya no comparten el código que los libera.
- Muchas formas `async` que fallaban en el build funcionan: desestructuración, `await` en asignaciones y condiciones, `onfail` y `catch` dentro de bucles, colecciones conservadas a través de un `await`.
- Los efectos escritos antes de un `await` se ejecutan en el orden en que están escritos.
- `string.search` devuelve una posición en caracteres.
- `for...in` recorre los campos en el orden en que se declaran.

### Web

- `match`, `defer`, `?`, `onfail`, la división entera, los desplazamientos, las conversiones, las comparaciones y las copias se comportan en el navegador como en nativo.
- Los textos y atributos se actualizan cuando cambia una prop, una función que llaman o una señal de módulo.
- El texto entre etiquetas es literal, así que un apóstrofo es solo un apóstrofo, y el espacio entre dos hijos en la misma línea se conserva.
- Los eventos de puntero, táctiles, de foco y de arrastre están tipados, con `currentTarget`, `relatedTarget` y `setDragImage`. Los elementos se pueden desplazar y pueden capturar el puntero.
- `files`, `readFileAsText`, `readFileAsDataUrl`, `currentDate` y `formatDate` son nuevos.
- `setCount((n) => n + 1)` actualiza una señal a partir de su valor actual.
- Un temporizador iniciado por un manejador de eventos vive tanto como el componente, y los iconos dentro de listas con clave se actualizan.
- `tyrus check` rechaza un `<Match>` fuera de un `<Switch>` (`E3327`), que desbordaba la pila en el navegador, y un hijo de `<Switch>` que no es un `<Match>` (`E3326`), que se omitía sin aviso.
- `condición && <elemento />` explica que `&&` no renderiza y ofrece `condición ? <elemento /> : <></>` como Quick Fix.
- La referencia de `tyrus:web` está organizada por tema, con páginas de [renderizado condicional](./modules/web/conditional-rendering.md), `Show`, `Switch` y `Match`, y todas las exportaciones enlazadas desde la vista general.

### HTTP y biblioteca estándar

- La plantilla `api` y el servidor informan de un fallo al arrancar y terminan con estado 1.
- Los handles de red se liberan una sola vez, también cuando se sacan de un `Result`.
- `Mutex`, `RwLock` y los canales guardan structs y listas de structs, y un lock se libera al final de su bloque.
- Los servidores, los tiempos límite de las búsquedas de nombres y el stream de `reply.stream()` se liberan.
- `joinAll`, `Promise.all` y `Promise.allSettled` aceptan promises de `void`, y las llamadas dentro de `Promise.allSettled` no necesitan `catch`.
- Los modelos de `tyrus:db` paginan por cursor.
- `tyrus:db` encuentra el archivo SQLite desde el directorio del proyecto, explica una tabla ausente y acepta literales enteros en los filtros.
- `tyrus:temporal` exporta `timeZone` y las diferencias redondeadas.
- `fetch` responde a un nombre bajo `.invalid` con `ERR_HTTP_FETCH_DNS` al instante, sin consultar la red.

### Herramientas

- `tyrus fmt` nunca cambia el significado de un programa: conserva los paréntesis necesarios, los escapes de cadena, los decorators y los imports, y formatear dos veces no cambia nada. Un resultado que difiera del original se rechaza y el archivo queda como estaba.
- `tyrus lint --fix` aplica todas las correcciones de un archivo.
- Todos los comandos aceptan `--help`.
- Los errores subrayan el nombre, campo, argumento o token exacto, aparecen una sola vez y sugieren el nombre que probablemente se quería.
- `==` y `!=` se explican, con corrección a `===` y `!==` (`E3324`).
- Todo error de sintaxis tiene posición y muestra los tokens como están escritos.
- Los errores de un `import` o `export` muestran el archivo, el lugar y el nombre que probablemente se quería, y los archivos que se importan entre sí aparecen también en el editor (`E3323`).
- El editor resuelve, renombra y muestra el tipo de los nombres declarados por patrones de `match` y por `catch`.
- El autocompletado, el hover y la ayuda de firma muestran todos los exports de los módulos `tyrus:*` con el tipo que el compilador verifica. El completion de `writeFileSync` ya no inserta un argumento `encoding`, tipos como `DragEvent` y `FsError` se ofrecen para importar y todo ejemplo mostrado en el hover compila.
- `tyrus fmt` conserva la comilla que necesita menos escapes: `'{"name":"Ada"}'` ya no se reescribe como `"{\"name\":\"Ada\"}"`, y los ejemplos de la documentación usan comillas simples cuando la cadena contiene comillas dobles.

## v0.2.0

Añade el módulo `tyrus:web` para aplicaciones de navegador, con componentes de interfaz, enrutamiento, estado reactivo, renderizado en el servidor y compilaciones WebAssembly. Añade `tyrus:icons` con componentes SVG de Lucide eliminables mediante tree-shaking. Hace opcional el archivo de entorno cuando no hay un esquema configurado y mejora el enlazado nativo en macOS y Windows. Incluye mayor compatibilidad con el lenguaje, el runtime, las herramientas y la documentación.

## v0.1.0

Lanzamiento inicial de Tyrus, con un lenguaje de tipos estáticos, compilación nativa y comprobaciones de ownership y borrowing. Incluye creación de proyectos, formatter, linter y Language Server.
