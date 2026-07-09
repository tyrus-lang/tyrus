---
title: rsts:utils
description: Helpers utilitários nativos expostos pelo rsts.
---

# rsts:utils

`rsts:utils` agrupa helpers nativos pequenos que são úteis em aplicações sem depender de Node.js.

## Imports

```typescript
import { env } from "rsts:utils";
```

## Acesso ao ambiente

Veja [Acesso ao ambiente](./env.md) para a referência focada.

Use `env` para leituras explícitas de variáveis de ambiente.

```typescript
import { env } from "rsts:utils";

const mode: string = env("APP_MODE") ?? "development";
console.log(mode);
```

## Fronteira de runtime

APIs utilitárias devem manter sintaxe TypeScript-like no código fonte e delegar o trabalho para runtime baseado em Rust. APIs que podem falhar devem documentar o comportamento de erro antes de serem tratadas como estáveis.
