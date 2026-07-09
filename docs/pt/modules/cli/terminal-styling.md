---
title: Estilo no terminal
description: Exemplos de styleText, figlet e spinner de rsts:cli.
---

# Estilo no terminal

`rsts:cli` inclui helpers para interfaces CLI polidas.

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

::: warning Prefira stderr para UI de terminal
Use stderr para mensagens estilizadas, banners e progresso para manter stdout limpo para dados.
:::
