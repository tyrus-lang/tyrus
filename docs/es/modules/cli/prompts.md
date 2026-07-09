---
title: Prompts
description: Helpers interactivos de prompt de rsts:cli.
---

# Prompts

Los helpers de prompt de `rsts:cli` recogen entrada tipada del terminal manteniendo UI chrome en stderr.

```rsts
import { confirm, prompt, select } from "rsts:cli";

const projectName: string = prompt("Project name");
const target: string = select("Target", ["script", "cli", "api"]);
const install: boolean = confirm("Install dependencies?");

console.log(projectName);
console.log(target);
console.log(install);
```

::: tip Mantén scripts amigables con pipes
Labels de prompt, opciones y progreso deben ser salida de UI de terminal. Valores finales legibles por máquina deben quedarse en stdout solo cuando el programa intencionalmente imprime datos.
:::
