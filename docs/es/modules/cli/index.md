---
title: rsts:cli
description: Helpers nativos de UI de terminal para programas CLI en rsts.
---

# rsts:cli

`rsts:cli` contiene helpers nativos para programas interactivos de terminal. Las salidas que pertenecen a la interfaz del terminal se escriben en stderr para mantener stdout limpio para datos y pipelines de shell.

## Imports

```typescript
import { confirm, figlet, prompt, select, spinner, styleText } from "rsts:cli";
```

## Prompts

Consulta la página [Prompts](./prompts.md) para la referencia enfocada.

Usa prompts para flujos interactivos pequeños que necesitan entrada tipada del usuario.

```typescript
import { confirm, prompt, select } from "rsts:cli";

const name: string = prompt("Project name");
const template: string = select("Template", ["api", "cli", "minimal"]);
const install: boolean = confirm("Install dependencies?");

console.log(name);
console.log(template);
console.log(install);
```

## Estilo en el terminal

Consulta la página [Estilo en el terminal](./terminal-styling.md) para ejemplos de `styleText`, `figlet` y `spinner`.

`styleText` formatea texto de terminal sin obligar a los programas a mezclar UI chrome en stdout.

```typescript
import { styleText } from "rsts:cli";

console.error(styleText("green", "ready"));
console.error(styleText(["bold", "cyan"], "rsts"));
```

## Figlet

`figlet` renderiza texto en banner para herramientas CLI.

```typescript
import { figlet } from "rsts:cli";

console.error(figlet("rsts"));
```

## Spinner

Usa `spinner` para trabajo CLI largo. Mantén los resultados finales legibles por máquina en stdout.

```typescript
import { spinner } from "rsts:cli";

const progress = spinner("Building");
progress.start();
progress.succeed("Built");
```
