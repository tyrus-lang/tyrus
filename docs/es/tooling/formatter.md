---
title: Formateador
description: Referencia completa de comandos y configuración de tyrus-fmt.
---

# Formateador

`tyrus fmt` formatea archivos fuente `.tyr` desde la raíz del proyecto. El formatter lee `tyrus-fmt.json` cuando existe; cada clave es opcional y las claves omitidas usan el default interno.

## Comandos

<!-- @include: ../../.fragments/tooling/formatter-commands.md -->

`tyrus fmt` reescribe archivos del proyecto en el lugar. `--check` verifica formato sin escribir archivos y es el modo adecuado para CI. `--stdout` imprime la salida formateada para rutas explícitas. `--init` crea o actualiza `tyrus-fmt.json` agregando opciones ausentes y preservando valores existentes. `--default` redefine `tyrus-fmt.json` a la configuración default completa.

## Configuración de ejemplo

<!-- @include: ../../.fragments/tooling/formatter-example-config.md -->

## Opciones

| Opción | Default | Valores | Finalidad |
|--------|---------|---------|-----------|
| `array_expand` | `"simple"` | `"simple"`, `"expand-all"` | Controla cuándo los arrays literales se expanden a varias líneas. |
| `blank_lines` | `"collapse"` | `"collapse"`, `"off"` | Controla líneas en blanco entre imports, declaraciones, statements y bloques de flujo. |
| `blank_lines_around_blocks` | `true` | `true`, `false` | Agrega líneas en blanco antes y después de statements de bloque y funciones. |
| `blank_lines_around_decorations` | `true` | `true`, `false` | Agrega separación alrededor de campos decorados en interface/type. |
| `brace_spacing` | `true` | `true`, `false` | Imprime objetos como `{ x: 1 }` o `{x: 1}`. |
| `brace_style` | `"same-line"` | `"same-line"`, `"next-line"` | Controla llaves de apertura en funciones y bloques de control. |
| `final_newline` | `true` | `true`, `false` | Garantiza newline final en el archivo. |
| `indent_style` | `"spaces"` | `"spaces"`, `"tab"` | Selecciona espacios o tabs para indentación. |
| `indent_width` | `4` | entero `>= 0` | Número de espacios por nivel cuando `indent_style` es `"spaces"`. |
| `imports_sort` | `true` | `true`, `false` | Ordena imports por ruta de módulo y mantiene imports `tyrus:*` primero. |
| `line_width` | `80` | entero `>= 0` | Expande arrays, objetos, argumentos de llamada y ternarios que exceden el ancho configurado. |
| `object_expand` | `"simple"` | `"simple"`, `"expand-all"` | Controla cuándo los objetos literales se expanden a varias líneas. |
| `pipeline_chain_layout` | `"line-by-line"` | `"line-by-line"`, `"inline"` | Controla el layout de chains con más de un `|>`. |
| `prefer_arrow_function` | `false` | `true`, `false` | Fuerza toda declaración de función de nivel superior a la forma arrow (`true`), o mantiene cada una en la forma en que fue escrita, mezclando `function` y arrow libremente (`false`). |
| `quote_style` | `"double"` | `"double"`, `"single"` | Selecciona comillas preferidas para strings. |
| `remove_unused_imports` | `true` | `true`, `false` | Elimina specifiers de import no usados o declaraciones completas de import no usado. |
| `trailing_comma` | `"es5"` | `"es5"`, `"all"`, `"none"` | Controla comas finales en arrays y objetos multi-line. |

## Campos decorados

`blank_lines_around_decorations` mantiene interfaces con muchos validators fáciles de leer.

<!-- @include: ../../.fragments/tooling/formatter-decorated-fields.md -->

## Antes y después

<!-- @include: ../../.fragments/tooling/formatter-before.md -->

<!-- @include: ../../.fragments/tooling/formatter-after.md -->

::: tip Usa `--check` en CI
`tyrus fmt --check` verifica formato sin escribir archivos, así que es el comando correcto para pull requests y pipelines de release.
:::

## Layout de pipeline

`pipeline_chain_layout` es útil para transformaciones funcionales porque cada paso sigue siendo fácil de revisar.

<!-- @include: ../../.fragments/tooling/formatter-pipeline-layout.md -->

Defínelo como `"inline"` cuando el proyecto prefiera chains cortas y compactas.

<!-- @include: ../../.fragments/tooling/formatter-pipeline-inline.md -->
