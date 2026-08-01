---
title: tyrus:os
description: Identificação multiplataforma do sistema operacional baseada no runtime do tyrus.
---

# tyrus:os

`tyrus:os` expõe informações multiplataforma sobre o sistema operacional em que o binário compilado está rodando: plataforma, arquitetura, hostname, versão do kernel, locale e a constante de fim de linha. É somente leitura e puramente informativo — informações no nível do processo (`pid`, `cwd()`, `memoryUsage()`, etc.) ficam no global embutido `process`, documentado em [Variáveis de Ambiente](../../docs/environment.md).

## Imports

<!-- @include: ../../../.fragments/modules/os/imports.md -->

## Funções e Constantes

| Export | Assinatura | Finalidade |
|--------|------------|------------|
| [`platform`](./platform.md) | `() => OsPlatform` | A plataforma alvo. |
| [`arch`](./arch.md) | `() => OsArch` | A arquitetura de CPU alvo. |
| [`EOL`](./eol.md) | `string` | A constante nativa de fim de linha. |
| [`hostname`](./hostname.md) | `() => string` | O hostname de rede da máquina. |
| [`release`](./release.md) | `() => string` | A versão de release/build do kernel. |
| [`systemName`](./system-name.md) | `() => string` | O nome do sistema no padrão POSIX (`uname -s`). |
| [`locale`](./locale.md) | `() => string` | O código de locale atual. |
| [`language`](./language.md) | `() => string` | O subtag de idioma do locale atual. |

Veja [`OsPlatform` e `OsArch`](./types.md) para os membros dos enums que `platform()`/`arch()` devolvem.

::: tip Valores não resolvidos nunca abortam o programa
`hostname()`, `release()`, e `systemName()` caem para `"unknown"` se o sistema operacional não reportar um valor. `locale()` e `language()` caem para `"und"` — o subtag padrão de "locale indeterminado" — se o locale reportado pelo SO não puder ser lido. Nenhuma dessas funções pode falhar o programa como um erro de filesystem falharia.
:::

## Exemplo

<!-- @include: ../../../.fragments/modules/os/example.md -->
