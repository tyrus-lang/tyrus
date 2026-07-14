---
title: Módulos nativos
description: APIs de runtime expostas por caminhos de import estáveis rsts:*.
---

# Módulos nativos

Módulos nativos expõem funcionalidades de runtime por caminhos de import estáveis `rsts:*`. Eles mantêm a API no código fonte em estilo TypeScript-like enquanto a implementação é baseada em Rust e linkada em binários nativos.

## Módulos disponíveis

| Módulo | Finalidade |
|--------|------------|
| [`rsts:fs`](./fs/) | Leitura e escrita síncrona de arquivos para programas nativos. |
| [`rsts:http`](./http/) | Servidor HTTP, rotas, resposta, status e helpers orientados a API. |
| [`rsts:cli`](./cli/) | Helpers interativos de prompt de terminal. |
| [`rsts:utils`](./utils/) | Helpers nativos de texto como estilo ANSI e banners FIGlet. |
| [`rsts:crypto`](./crypto/) | Primitivas criptográficas: digest, HMAC, AES-256-GCM, Argon2, JWT e aleatório seguro. |

## Estilo de import

```rsts
import { readFileSync } from "rsts:fs";
import { HttpStatus } from "rsts:http";
import { input } from "rsts:cli";
import { styleText } from "rsts:utils";
import { sha256, hmacSha256, cipher, jwt } from "rsts:crypto";
```

Imports `rsts:*` são resolvidos pelo compilador. Eles não são pacotes npm e não dependem de Node.js.

## Fronteira de runtime

Módulos nativos devem documentar imports públicos, tipos de retorno, comportamento de erro e diagnósticos antes de serem tratados como estáveis. APIs que imprimem UI chrome de terminal usam stderr para manter stdout reservado à saída normal do programa.
