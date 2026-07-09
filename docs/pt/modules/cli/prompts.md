---
title: Prompts
description: Helpers interativos de prompt do rsts:cli.
---

# Prompts

Helpers de prompt de `rsts:cli` coletam entrada tipada do terminal mantendo UI chrome em stderr.

```rsts
import { confirm, prompt, select } from "rsts:cli";

const projectName: string = prompt("Project name");
const target: string = select("Target", ["script", "cli", "api"]);
const install: boolean = confirm("Install dependencies?");

console.log(projectName);
console.log(target);
console.log(install);
```

::: tip Mantenha scripts amigáveis a pipes
Labels de prompt, escolhas e progresso devem ser saída de UI de terminal. Valores finais legíveis por máquina devem ficar em stdout apenas quando o programa intencionalmente imprime dados.
:::
