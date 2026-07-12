---
title: VS Code
description: Experiencia de edición de rsts en VS Code con diagnósticos, completion, hover, inlay hints, semantic tokens y Quick Fixes.
---

# VS Code

La extensión de VS Code es un cliente para el servidor compartido `rsts lsp`. Debe sentirse como una experiencia nativa de lenguaje manteniendo las reglas semánticas en el compilador y el Language Server.

## Instalar y abrir

Haz build o instala la extensión desde `editors/vscode`, luego abre un proyecto que contiene archivos `.rsts`.

```bash
cd editors/vscode
npm run package
code --install-extension rsts-language-support-*.vsix
```

La extensión se selecciona automáticamente como formatter predeterminado para archivos `.rsts` y habilita el formato al guardar. Estos valores predeterminados no agregan entradas a `settings.json`, y la configuración explícita del usuario o workspace tiene prioridad. Abre Settings con `Ctrl+,` y busca `rsts`, o busca `@ext:rsts.rsts-language-support` para mostrar solo la configuración de la extensión.

El logotipo de rsts identifica la extensión en la vista Extensions, y los archivos `.rsts` exponen el icono del lenguaje rsts en el Explorer. Un tema de iconos de archivo de terceros puede reemplazar intencionalmente los iconos aportados por los lenguajes con su propio diseño.

::: tip Inteligencia compartida
VS Code, Neovim, Zed e IntelliJ/WebStorm deben recibir los mismos diagnósticos y code intelligence desde `rsts lsp`.
:::

## Diagnósticos

Los diagnósticos del compilador y del linter aparecen como squiggles en el editor y en el panel Problems. De forma predeterminada, la extensión también agrega un fondo translúcido a toda la línea: rojo para errores y amarillo para warnings. El squiggle y su range preciso de origen permanecen visibles.

Define `rsts.diagnostics.highlightWholeLine` como `false` en `settings.json` para desactivar el fondo de línea completa sin cambiar los diagnósticos. Como alternativa, presiona `Ctrl+,`, busca `rsts`, encuentra **Rsts › Diagnostics: Highlight Whole Line** y desmarca la casilla.

```rsts
const maxUsers: u32 = "100"; // [!code error]
let retries: i32 = 3; // [!code warning]
console.log(retries);
```

Feedback esperado en el editor:

| Origen | Severidad | Ejemplo |
|--------|-----------|---------|
| Compilador | Error | `expected i32, found string` |
| Linter | Warning | `retries is never reassigned` |
| Schema de formatter/lint config | Error o warning | Claves desconocidas o inválidas en `rsts-fmt.json` y `rsts-lint.json`. |

## Completion

Completion incluye símbolos locales, símbolos importados, exports de módulos nativos, keywords, tipos primitivos, validator decorators, campos de objeto y miembros de arrays, strings, `RegExp`, `HttpRouter`, `HttpStatus` y `HttpError`.

```rsts
import { HttpStatus } from "rsts:http";

reply.status(HttpStatus.); // [!code focus]
```

## Hover y Signature Help

Hover muestra tipos inferidos, firmas de imports nativos, campos de interface, documentación de validators y diagnósticos. Signature help muestra nombres de parámetros y el argumento activo mientras completas una llamada.

```rsts
import { readFileSync } from "rsts:fs";

const contents = readFileSync("README.md", "utf8");
```

::: details Ejemplo de hover
```text
readFileSync: (path: string, encoding: string) => string
```
:::

## Inlay hints

El Language Server proporciona inlay hints de nombres de parámetros y tipos inferidos.

```rsts
const names = ["Ada", "Grace"];
sendEmail("ada@example.com", "Welcome");
```

Hints esperados:

```text
const names: string[] = ["Ada", "Grace"];
sendEmail(to: "ada@example.com", subject: "Welcome");
```

## Quick Fixes

Quick Fixes están disponibles cuando la edición es determinística.

```diff
- let retries: i32 = 3;
+ const retries: i32 = 3;
```

Ejemplos incluyen importar un símbolo ausente, eliminar imports no usados y aplicar `prefer-const`.

## Semantic highlighting

Semantic tokens mejoran la coloración de símbolos, tipos primitivos, tipos nativos, interfaces, type aliases, keywords, literal keywords y palabras reservadas para recursos futuros del lenguaje.

::: warning Highlighting no es validación semántica
Los colores de sintaxis ayudan a la lectura, pero los diagnósticos del compilador y del linter son la fuente de verdad para la corrección.
:::
