---
title: Estilo en el terminal
description: Ejemplos de styleText, figlet y spinner de rsts:cli.
---

# Estilo en el terminal

`rsts:cli` incluye helpers para interfaces CLI pulidas.

## styleText

```rsts
import { styleText } from "rsts:cli";

console.error(styleText("green", "created"));
console.error(styleText(["bold", "cyan"], "rsts"));
```

## figlet

```rsts
import { figlet } from "rsts:cli";

console.error(figlet("rsts"));
```

## spinner

```rsts
import { spinner } from "rsts:cli";

const progress = spinner("Building");
progress.start();
progress.succeed("Built");
```

::: warning Prefiere stderr para UI de terminal
Usa stderr para mensajes estilizados, banners y progreso para mantener stdout limpio para datos.
:::
