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
| [`rsts:cli`](./cli/) | Prompts de terminal, estilos, spinners e helpers de apresentação CLI. |
| [`rsts:utils`](./utils/) | Pequenas utilidades de runtime como acesso ao ambiente. |

## Estilo de import

```typescript
import { readFileSync } from "rsts:fs";
import { HttpStatus } from "rsts:http";
import { prompt } from "rsts:cli";
import { env } from "rsts:utils";
```

Imports `rsts:*` são resolvidos pelo compilador. Eles não são pacotes npm e não dependem de Node.js.

## Fronteira de runtime

Módulos nativos devem documentar imports públicos, tipos de retorno, comportamento de erro e diagnósticos antes de serem tratados como estáveis. APIs que imprimem UI chrome de terminal usam stderr para manter stdout reservado à saída normal do programa.
