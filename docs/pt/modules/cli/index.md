---
title: rsts:cli
description: Helpers nativos de UI de terminal para programas CLI em rsts.
---

# rsts:cli

`rsts:cli` contém helpers nativos para programas interativos de terminal. Saídas que fazem parte da interface do terminal são escritas em stderr para manter stdout limpo para dados e pipelines de shell.

## Imports

```typescript
import { confirm, figlet, prompt, select, spinner, styleText } from "rsts:cli";
```

## Prompts

Veja a página [Prompts](./prompts.md) para a referência focada.

Use prompts para fluxos interativos pequenos que precisam de entrada tipada do usuário.

```typescript
import { confirm, prompt, select } from "rsts:cli";

const name: string = prompt("Project name");
const template: string = select("Template", ["api", "cli", "minimal"]);
const install: boolean = confirm("Install dependencies?");

console.log(name);
console.log(template);
console.log(install);
```

## Estilo no terminal

Veja a página [Estilo no terminal](./terminal-styling.md) para exemplos de `styleText`, `figlet` e `spinner`.

`styleText` formata texto de terminal sem obrigar programas a misturar UI chrome no stdout.

```typescript
import { styleText } from "rsts:cli";

console.error(styleText("green", "ready"));
console.error(styleText(["bold", "cyan"], "rsts"));
```

## Figlet

`figlet` renderiza texto em banner para ferramentas CLI.

```typescript
import { figlet } from "rsts:cli";

console.error(figlet("rsts"));
```

## Spinner

Use `spinner` para trabalho CLI demorado. Mantenha resultados finais legíveis por máquina no stdout.

```typescript
import { spinner } from "rsts:cli";

const progress = spinner("Building");
progress.start();
progress.succeed("Built");
```
