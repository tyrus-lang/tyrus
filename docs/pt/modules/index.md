---
title: Módulos nativos
description: APIs de runtime expostas por caminhos de import estáveis tyrus:*.
---

# Módulos nativos

Módulos nativos expõem funcionalidades de runtime por caminhos de import estáveis `tyrus:*`. Eles mantêm a API no código fonte em estilo TypeScript-like enquanto a implementação é baseada em Rust e linkada em binários nativos. Todo módulo faz parte da distribuição padrão — sem package manager, sem npm install, sem runtime externo.

## Módulos disponíveis

| Módulo | Finalidade |
|--------|------------|
| [`tyrus:fs`](./fs/) | Leitura e escrita síncrona de arquivos para programas nativos. |
| [`tyrus:http`](./http/) | Servidor HTTP, rotas, resposta, status e helpers orientados a API. |
| [`tyrus:cli`](./cli/) | Helpers interativos de prompt de terminal. |
| [`tyrus:utils`](./utils/) | Helpers nativos de texto como estilo ANSI e banners FIGlet. |
| [`tyrus:crypto`](./crypto/) | Primitivas criptográficas: digest, HMAC, AES-256-GCM, Argon2, JWT e aleatório seguro. |
| [`tyrus:tasks`](./tasks/) | Gerenciamento cooperativo de async tasks: cancelamento e suspensão temporizada. |

## Estilo de import

```tyrus
import { readFileSync } from "tyrus:fs";
import { HttpStatus } from "tyrus:http";
import { input } from "tyrus:cli";
import { styleText } from "tyrus:utils";
import { digest, hmac, cipher, jwt } from "tyrus:crypto";
import { cancel, sleep } from "tyrus:tasks";
```

Imports `tyrus:*` são resolvidos pelo compilador. Eles não são pacotes npm e não dependem de Node.js.

## Usando módulos juntos

Módulos nativos se compõem naturalmente. Um projeto CLI típico pode ler config do filesystem, pedir input e aplicar estilos:

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";
import { input, confirm } from "tyrus:cli";
import { styleText } from "tyrus:utils";

const name: string = input({ message: "Project name?" });
const proceed: boolean = confirm({ message: `Create "${name}"?` });

if (proceed) {
    writeFileSync(`${name}/main.tyr`, `console.log("hello from ${name}");`, "utf8");
    console.log(styleText("green", `Created ${name}`)); // "\x1b[32mCreated project\x1b[0m"
}
```

## Fronteira de runtime

Módulos nativos devem documentar imports públicos, tipos de retorno, comportamento de erro e diagnósticos antes de serem tratados como estáveis. APIs que imprimem UI chrome de terminal usam stderr para manter stdout reservado à saída normal do programa.
